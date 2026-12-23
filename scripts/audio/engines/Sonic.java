// Host driver for ../speed.py. Runs the Media3 speed processor the Android app
// ships, from its own classes, on 48 kHz stereo PCM16. No device or emulator.
import androidx.media3.common.audio.AudioProcessingPipeline;
import androidx.media3.common.audio.AudioProcessor;
import androidx.media3.common.audio.SonicAudioProcessor;
import com.google.common.collect.ImmutableList;
import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

class Sonic {
  static final int RATE = 48_000, FRAME = 4, BLOCK = 1024 * FRAME, ENCODING_PCM_16BIT = 2;

  final SonicAudioProcessor sonic = new SonicAudioProcessor();
  final AudioProcessingPipeline pipeline = new AudioProcessingPipeline(ImmutableList.of(sonic));
  final ByteArrayOutputStream out = new ByteArrayOutputStream();
  final byte[] pcm;

  Sonic(byte[] pcm, float speed) throws Exception {
    this.pcm = pcm;
    pipeline.configure(new AudioProcessor.AudioFormat(RATE, 2, ENCODING_PCM_16BIT));
    speed(speed);
  }

  // The sink applies a new speed by flushing the pipeline. See DefaultAudioSink.
  void speed(float speed) {
    sonic.setSpeed(speed);
    pipeline.flush(AudioProcessor.StreamMetadata.DEFAULT);
  }

  void consume() {
    for (ByteBuffer b = pipeline.getOutput(); b.hasRemaining(); b = pipeline.getOutput()) {
      byte[] bytes = new byte[b.remaining()];
      b.get(bytes);
      out.write(bytes, 0, bytes.length);
    }
  }

  void feed(int from, int to) {
    for (int at = from; at < to; at += BLOCK) {
      int n = Math.min(BLOCK, to - at);
      ByteBuffer b = ByteBuffer.allocateDirect(n).order(ByteOrder.nativeOrder());
      b.put(pcm, at, n).flip();
      if (!pipeline.isOperational()) {
        // An inactive pipeline is bypassed by the sink at 1x.
        out.write(pcm, at, n);
        continue;
      }
      while (b.hasRemaining()) {
        pipeline.queueInput(b);
        consume();
      }
    }
  }

  void drain() {
    if (!pipeline.isOperational()) return;
    pipeline.queueEndOfStream();
    while (!pipeline.isEnded()) consume();
  }

  static int at(String seconds) {
    return (int) Math.round(Double.parseDouble(seconds) * RATE) * FRAME;
  }

  public static void main(String[] args) throws Exception {
    byte[] pcm = Files.readAllBytes(Path.of(args[1]));
    float speed = Float.parseFloat(args[3]);
    List<String> marks = new ArrayList<>();
    String report;
    Sonic run = null;
    switch (args[0]) {
      case "scale" -> {
        double best = Double.MAX_VALUE;
        for (int i = 0; i < Integer.parseInt(args[4]); i++) {
          run = new Sonic(pcm, speed);
          long start = System.nanoTime();
          run.feed(0, pcm.length);
          run.drain();
          best = Math.min(best, (System.nanoTime() - start) / 1e6);
        }
        report = "\"ms\":" + best;
      }
      case "changes" -> {
        run = new Sonic(pcm, speed);
        int from = 0;
        for (int i = 4; i < args.length; i++) {
          String[] parts = args[i].split(":");
          run.feed(from, from = at(parts[0]));
          int frame = run.out.size() / FRAME;
          // DefaultAudioSink drains the old speed before it applies the next.
          run.drain();
          run.speed(Float.parseFloat(parts[1]));
          marks.add("{\"frame\":" + frame + ",\"speed\":" + parts[1] + "}");
        }
        run.feed(from, pcm.length);
        run.drain();
        report = "\"changes\":" + marks;
      }
      case "seek" -> {
        run = new Sonic(pcm, speed);
        run.feed(0, at("1"));
        for (int i = 4; i < args.length; i++) {
          int frame = run.out.size() / FRAME, from = at(args[i]), needed = 0;
          long start = System.nanoTime();
          run.pipeline.flush(AudioProcessor.StreamMetadata.DEFAULT);
          while (run.out.size() / FRAME == frame) {
            run.feed(from + needed, from + needed + BLOCK);
            needed += BLOCK;
          }
          double ms = (System.nanoTime() - start) / 1e6;
          run.feed(from + needed, Math.min(pcm.length, from + (int) (1.5 * RATE) * FRAME));
          marks.add("{\"frame\":" + frame + ",\"target\":" + args[i] + ",\"position\":" + args[i]
              + ",\"ms\":" + ms + ",\"input_frames\":" + needed / FRAME + "}");
        }
        report = "\"seeks\":" + marks;
      }
      default -> throw new IllegalArgumentException(args[0]);
    }
    Files.write(Path.of(args[2]), run.out.toByteArray());
    System.out.println("{" + report + "}");
  }
}
