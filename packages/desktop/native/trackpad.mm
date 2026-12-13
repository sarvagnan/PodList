#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#include <node_api.h>

#include <cmath>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <utility>

namespace {
id monitor = nil;
__weak NSView *contentView = nil;
napi_threadsafe_function listener = nullptr;
NSEvent *injectedEvent = nil;
enum class TrackpadPhase { idle, mayBegin, scrolling };
TrackpadPhase trackpadPhase = TrackpadPhase::idle;

struct Scroll {
  const char *phase;
  NSPoint point;
  double dx;
  double dy;
};

void RemoveMonitor(void *) {
  if (monitor) [NSEvent removeMonitor:monitor];
  monitor = nil;
  contentView = nil;
  trackpadPhase = TrackpadPhase::idle;
  if (listener) napi_release_threadsafe_function(listener, napi_tsfn_abort);
  listener = nullptr;
}

napi_value Stop(napi_env env, napi_callback_info) {
  if (listener) {
    napi_remove_env_cleanup_hook(env, RemoveMonitor, nullptr);
    RemoveMonitor(nullptr);
  }
  return nullptr;
}

void Deliver(napi_env env, napi_value callback, void *, void *data) {
  const std::unique_ptr<Scroll> sample(static_cast<Scroll *>(data));
  // Node drains queued data with a null environment when the monitor is torn down.
  if (!env || !callback) return;
  napi_value receiver, args[5];
  napi_get_undefined(env, &receiver);
  napi_create_string_utf8(env, sample->phase, NAPI_AUTO_LENGTH, &args[0]);
  napi_create_double(env, sample->point.x, &args[1]);
  napi_create_double(env, sample->point.y, &args[2]);
  napi_create_double(env, sample->dx, &args[3]);
  napi_create_double(env, sample->dy, &args[4]);
  napi_call_function(env, receiver, callback, 5, args, nullptr);
}

// Convert Cocoa view coordinates to points from the web content's top left.
NSPoint FromWindow(NSView *view, NSPoint point) {
  point = [view convertPoint:point fromView:nil];
  const NSRect bounds = view.bounds;
  return NSMakePoint(point.x - NSMinX(bounds),
                     view.isFlipped ? point.y - NSMinY(bounds) : NSMaxY(bounds) - point.y);
}

void Forward(NSEvent *event) {
  NSView *view = contentView;
  NSWindow *window = view.window;
  if (!window || (event.window != window && event != injectedEvent)) return;
  if (event.momentumPhase != NSEventPhaseNone) return;

  const char *phase;
  const bool precise = event.hasPreciseScrollingDeltas;
  switch (event.phase) {
    // Two fingers on a trackpad send MayBegin before Began. A Magic Mouse can
    // also send precise phased events, but does not send MayBegin.
    case NSEventPhaseMayBegin:
      trackpadPhase = TrackpadPhase::mayBegin;
      return;
    case NSEventPhaseBegan:
      if (std::exchange(trackpadPhase, TrackpadPhase::idle) != TrackpadPhase::mayBegin) return;
      trackpadPhase = TrackpadPhase::scrolling;
      phase = "began";
      break;
    case NSEventPhaseChanged:
      if (trackpadPhase != TrackpadPhase::scrolling || !precise) return;
      phase = "changed";
      break;
    case NSEventPhaseEnded:
    case NSEventPhaseCancelled:
      if (std::exchange(trackpadPhase, TrackpadPhase::idle) != TrackpadPhase::scrolling) return;
      phase = event.phase == NSEventPhaseEnded ? "ended" : "cancelled";
      break;
    default: return;
  }
  constexpr NSEventModifierFlags modifiers =
      NSEventModifierFlagShift | NSEventModifierFlagControl |
      NSEventModifierFlagOption | NSEventModifierFlagCommand;
  if ((event.modifierFlags & modifiers) || NSEvent.pressedMouseButtons) phase = "cancelled";

  // A CGEvent converted in-process can have a screen location and no NSWindow.
  const NSPoint location = event.window == window
      ? event.locationInWindow : [window convertPointFromScreen:event.locationInWindow];
  // Both loops run on the Cocoa main thread, but AppKit may call outside a V8
  // context. Queue in order without blocking, then deliver in Node's scope.
  auto *sample = new Scroll{
      phase, FromWindow(view, location),
      precise ? event.scrollingDeltaX : 0, precise ? event.scrollingDeltaY : 0};
  if (napi_call_threadsafe_function(listener, sample, napi_tsfn_nonblocking) != napi_ok)
    delete sample;
}

napi_value Start(napi_env env, napi_callback_info info) {
  size_t count = 2;
  napi_value args[2];
  void *data;
  size_t size;
  napi_valuetype type;
  if (!NSThread.isMainThread || napi_get_cb_info(env, info, &count, args, nullptr, nullptr) != napi_ok ||
      count != 2 || napi_get_buffer_info(env, args[0], &data, &size) != napi_ok ||
      size != sizeof(void *) || napi_typeof(env, args[1], &type) != napi_ok || type != napi_function) {
    napi_throw_type_error(env, nullptr, "Expected a macOS window handle and a main-thread listener");
    return nullptr;
  }

  void *handle;
  std::memcpy(&handle, data, sizeof(handle));
  Stop(env, nullptr);
  napi_value name;
  napi_create_string_utf8(env, "PodListTrackpad", NAPI_AUTO_LENGTH, &name);
  if (napi_create_threadsafe_function(env, args[1], nullptr, name, 0, 1,
      nullptr, nullptr, nullptr, Deliver, &listener) != napi_ok) {
    napi_throw_error(env, nullptr, "Could not attach the PodList trackpad listener");
    return nullptr;
  }
  napi_unref_threadsafe_function(env, listener);
  napi_add_env_cleanup_hook(env, RemoveMonitor, nullptr);
  contentView = (__bridge NSView *)handle;
  monitor = [NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskScrollWheel
      handler:^NSEvent *(NSEvent *event) {
        Forward(event);
        return event;
      }];
  if (!monitor) {
    Stop(env, nullptr);
    napi_throw_error(env, nullptr, "Could not install the macOS scroll monitor");
  }
  return nullptr;
}

napi_value SendTestScroll(napi_env env, napi_callback_info info) {
  constexpr size_t sampleSize = 6;
  size_t count = sampleSize;
  napi_value args[sampleSize];
  double values[sampleSize];
  NSView *view = contentView;
  NSWindow *window = view.window;
  if (!NSThread.isMainThread || !window ||
      napi_get_cb_info(env, info, &count, args, nullptr, nullptr) != napi_ok || count != sampleSize) {
    napi_throw_error(env, nullptr, "Expected a monitored window and x, y, dx, dy, phase, momentum");
    return nullptr;
  }
  for (size_t i = 0; i < sampleSize; ++i) {
    if (napi_get_value_double(env, args[i], &values[i]) != napi_ok ||
        !std::isfinite(values[i]) || std::abs(values[i]) > 100000) {
      napi_throw_type_error(env, nullptr, "Invalid test scroll sample");
      return nullptr;
    }
  }
  const auto [x, y, dx, dy, phase, momentum] = values;
  const NSRect bounds = view.bounds;
  const NSPoint local = NSMakePoint(NSMinX(bounds) + x,
      view.isFlipped ? NSMinY(bounds) + y : NSMaxY(bounds) - y);
  const NSPoint screen = [window convertPointToScreen:[view convertPoint:local toView:nil]];
  const NSRect primary = NSScreen.screens.firstObject.frame;
  CGEventRef cg = CGEventCreateScrollWheelEvent2(
      nullptr, kCGScrollEventUnitPixel, 2, std::lround(dy), std::lround(dx), 0);
  if (!cg) {
    napi_throw_error(env, nullptr, "Could not create a test scroll event");
    return nullptr;
  }
  CGEventSetLocation(cg, CGPointMake(screen.x, NSMaxY(primary) - screen.y));
  CGEventSetIntegerValueField(cg, kCGMouseEventWindowUnderMousePointer, window.windowNumber);
  CGEventSetIntegerValueField(cg, kCGMouseEventWindowUnderMousePointerThatCanHandleThisEvent,
                              window.windowNumber);
  CGEventSetIntegerValueField(cg, kCGScrollWheelEventIsContinuous, 1);
  CGEventSetIntegerValueField(cg, kCGScrollWheelEventScrollPhase, phase);
  CGEventSetIntegerValueField(cg, kCGScrollWheelEventMomentumPhase, momentum);
  NSEvent *event = [NSEvent eventWithCGEvent:cg];
  CFRelease(cg);
  if (!event) {
    napi_throw_error(env, nullptr, "Could not convert the test scroll event");
    return nullptr;
  }
  injectedEvent = event;
  [NSApp sendEvent:event];
  injectedEvent = nil;
  return nullptr;
}
}  // namespace

NAPI_MODULE_INIT() {
  const napi_property_descriptor methods[] = {
      {"start", nullptr, Start, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"stop", nullptr, Stop, nullptr, nullptr, nullptr, napi_default, nullptr},
      {"sendTestScroll", nullptr, SendTestScroll, nullptr, nullptr, nullptr, napi_default, nullptr},
  };
  const char *testing = std::getenv("PODLIST_TEST_TRACKPAD");
  napi_define_properties(env, exports, testing && std::strcmp(testing, "1") == 0 ? 3 : 2, methods);
  return exports;
}
