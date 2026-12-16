"""Regression cases for the Boat rotation supplement."""

import unittest
from xml.etree import ElementTree as ET

from verify_rotation import KEYBOARD_STEPS, editor_checks, keyboard_checks, player_checks, resumed_edit_checks


def draft(top=400, height=48, action_y=135):
    return ET.fromstring(f"""
        <hierarchy>
            <node text="New View" bounds="[0,0][1500,70]"/>
            <node class="android.widget.EditText" text="New View" bounds="[100,90][850,250]"/>
            <node text="Name" bounds="[120,90][204,{90 + height}]"/>
            <node text="Show Episodes where" bounds="[100,{top}][530,{top + 40}]"/>
            <node text="Create View" bounds="[900,{action_y}][1120,{action_y + 45}]"/>
        </hierarchy>
    """)


class RotationTests(unittest.TestCase):
    def test_resumed_typing_needs_a_focused_edit_in_the_same_process(self):
        stem = "phone/keyboard/4b-typed"
        visible = b'{"pid":"42","ime":true}'
        field = draft()
        node = field.find("node[@class]")
        files = {"phone/keyboard/4-retap.json": visible, stem + ".json": visible, stem + ".png": b""}
        for value, focused, accepted in (("Travel", "true", False), ("TraQvel", "false", False),
                                         ("TraQvel", "true", True), ("Q", "true", False),
                                         ("TravQel", "true", False), ("QTravel", "true", False)):
            node.attrib.update(text=value, focused=focused)
            files[stem + ".xml"] = ET.tostring(field)
            failures = list(resumed_edit_checks(files.__getitem__, "phone"))
            self.assertEqual(not failures, accepted)

    def test_keyboard_stays_closed_through_scrolling_and_reopens_only_on_tap(self):
        field = draft()
        field.find("node[@class]").attrib.update(text="Travel", focused="true")
        files = {
            "cover/custom-view/3-portrait.json": b'{"pid":"42"}',
            "cover/custom-view/3-portrait.xml": ET.tostring(field),
            "cover/keyboard/events.json": b"[]",
        }
        for step in KEYBOARD_STEPS:
            stem = "cover/keyboard/" + step
            files[stem + ".xml"] = ET.tostring(field) if step != "2-bottom" else (
                b'<hierarchy><node text="Show" bounds="[0,0][20,30]"/>'
                b'<node text="Create View" bounds="[0,40][20,70]"/></hierarchy>'
            )
            files[stem + ".json"] = b'{"pid":"42","ime":false}'
            files[stem + ".png"] = b""
        visible = b'{"pid":"42","ime":true}'
        files["cover/keyboard/4-retap.json"] = visible
        self.assertEqual(list(keyboard_checks(files.__getitem__, "cover")), [])
        bottom = "cover/keyboard/2-bottom.xml"
        original = files[bottom]
        files[bottom] = original.replace(b"</hierarchy>",
            b'<node class="android.widget.EditText" text="Travel" focused="true" '
            b'bounds="[100,90][850,158]"/></hierarchy>')
        self.assertEqual(list(keyboard_checks(files.__getitem__, "cover")),
                         ["cover/keyboard/2-bottom: cropped Name still has focus"])
        files[bottom] = original
        files["cover/keyboard/1-dismiss.json"] = visible
        files["cover/keyboard/5-dismiss.json"] = visible
        failures = list(keyboard_checks(files.__getitem__, "cover"))
        self.assertEqual(len(failures), 2)
        self.assertIn("1-dismiss", failures[0])
        self.assertIn("5-dismiss", failures[1])

    def test_field_is_distinct_from_title_and_small_rounding_is_allowed(self):
        trees = [draft(), draft(height=47), draft(top=396)]
        self.assertEqual(list(editor_checks("view", "phone", trees)), [])

    def test_clipped_label_drift_and_stacked_actions_are_independent(self):
        trees = [draft(), draft(height=26, action_y=300), draft(top=336)]
        failures = list(editor_checks("view", "phone", trees))
        self.assertEqual(len(failures), 3)
        self.assertIn("26 px", failures[0])
        self.assertIn("-24.4 dp", failures[1])
        self.assertIn("Create View", failures[2])

    def test_playback_must_advance_on_the_same_entry(self):
        def player(time, entry="1"):
            return ET.fromstring(f"""
                <hierarchy>
                    <node content-desc="Playlist · Entry {entry}"/>
                    <node content-desc="Pause"/>
                    <node text="{time}"/>
                </hierarchy>
            """)

        start = [player("0:59"), player("1:05")]
        self.assertEqual(list(player_checks(start + [player("1:12")])), [])
        self.assertTrue(list(player_checks(start + [player("1:05")])))
        self.assertTrue(list(player_checks(start + [player("1:12", "2")])))
