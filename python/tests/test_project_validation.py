import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from motion_mcp.server import _reorder_layer, _validate_project, _workspace_path


def valid_project():
    return {
        "schema_version": "0.2",
        "name": "Test Project",
        "composition": {
            "width": 640,
            "height": 360,
            "fps": 30.0,
            "duration_seconds": 4.0,
            "layers": [
                {
                    "kind": "shape",
                    "id": "circle",
                    "shape": "ellipse",
                    "width": 80.0,
                    "height": 80.0,
                    "fill": {"r": 1.0, "g": 0.5, "b": 0.0, "a": 1.0},
                    "start_seconds": 0.0,
                    "end_seconds": 4.0,
                    "transform": {
                        "x": 320.0,
                        "y": 180.0,
                        "scale_x": 1.0,
                        "scale_y": 1.0,
                        "rotation_degrees": 0.0,
                        "opacity": 1.0,
                    },
                    "animation": {},
                }
            ],
        },
    }


class ProjectValidationTests(unittest.TestCase):
    def test_accepts_valid_project(self):
        _validate_project(valid_project())

    def test_rejects_duplicate_layer_ids(self):
        project = valid_project()
        project["composition"]["layers"].append(
            dict(project["composition"]["layers"][0])
        )
        with self.assertRaisesRegex(ValueError, "Duplicate layer ID"):
            _validate_project(project)

    def test_rejects_keyframes_out_of_order(self):
        project = valid_project()
        project["composition"]["layers"][0]["animation"] = {
            "x": {
                "keyframes": [
                    {"time_seconds": 2.0, "value": 10.0, "easing": "linear"},
                    {"time_seconds": 1.0, "value": 20.0, "easing": "linear"},
                ]
            }
        }
        with self.assertRaisesRegex(ValueError, "strictly increasing"):
            _validate_project(project)

    def test_rejects_invalid_opacity_keyframe(self):
        project = valid_project()
        project["composition"]["layers"][0]["animation"] = {
            "opacity": {
                "keyframes": [
                    {"time_seconds": 1.0, "value": 1.5, "easing": "linear"}
                ]
            }
        }
        with self.assertRaisesRegex(ValueError, "Opacity keyframe"):
            _validate_project(project)

    def test_accepts_valid_shape_gradient(self):
        project = valid_project()
        project["composition"]["layers"][0]["gradient"] = {
            "start": {"r": 1.0, "g": 0.0, "b": 0.0, "a": 1.0},
            "end": {"r": 0.0, "g": 0.0, "b": 1.0, "a": 1.0},
            "angle_degrees": 45.0,
        }
        _validate_project(project)

    def test_rejects_gradient_color_out_of_range(self):
        project = valid_project()
        project["composition"]["layers"][0]["gradient"] = {
            "start": {"r": 2.0, "g": 0.0, "b": 0.0, "a": 1.0},
            "end": {"r": 0.0, "g": 0.0, "b": 1.0, "a": 1.0},
            "angle_degrees": 0.0,
        }
        with self.assertRaisesRegex(ValueError, "between 0 and 1"):
            _validate_project(project)

    def test_accepts_valid_gaussian_blur_radius(self):
        project = valid_project()
        project["composition"]["layers"][0]["blur_radius"] = 12.5
        _validate_project(project)

    def test_rejects_excessive_gaussian_blur_radius(self):
        project = valid_project()
        project["composition"]["layers"][0]["blur_radius"] = 65.0
        with self.assertRaisesRegex(ValueError, "blur_radius"):
            _validate_project(project)

    def test_accepts_valid_glow_radius(self):
        project = valid_project()
        project["composition"]["layers"][0]["glow_radius"] = 18.0
        _validate_project(project)

    def test_rejects_excessive_glow_radius(self):
        project = valid_project()
        project["composition"]["layers"][0]["glow_radius"] = 65.0
        with self.assertRaisesRegex(ValueError, "glow_radius"):
            _validate_project(project)

    def test_accepts_valid_drop_shadow(self):
        project = valid_project()
        project["composition"]["layers"][0]["drop_shadow"] = {
            "color": {"r": 0.0, "g": 0.0, "b": 0.0, "a": 0.65},
            "offset_x": 8.0,
            "offset_y": 12.0,
            "blur_radius": 6.0,
        }
        _validate_project(project)

    def test_rejects_invalid_drop_shadow_blur(self):
        project = valid_project()
        project["composition"]["layers"][0]["drop_shadow"] = {
            "color": {"r": 0.0, "g": 0.0, "b": 0.0, "a": 0.65},
            "offset_x": 8.0,
            "offset_y": 12.0,
            "blur_radius": 65.0,
        }
        with self.assertRaisesRegex(ValueError, "drop_shadow.blur_radius"):
            _validate_project(project)

    def test_accepts_valid_track_matte_reference(self):
        project = valid_project()
        matte = dict(project["composition"]["layers"][0])
        matte["id"] = "matte-source"
        project["composition"]["layers"].append(matte)
        project["composition"]["layers"][0]["track_matte"] = {
            "source_layer_id": "matte-source",
            "mode": "alpha",
        }
        _validate_project(project)

    def test_rejects_missing_track_matte_source(self):
        project = valid_project()
        project["composition"]["layers"][0]["track_matte"] = {
            "source_layer_id": "missing",
            "mode": "alpha",
        }
        with self.assertRaisesRegex(ValueError, "different existing layer"):
            _validate_project(project)

    def test_rejects_unknown_track_matte_mode(self):
        project = valid_project()
        matte = dict(project["composition"]["layers"][0])
        matte["id"] = "matte-source"
        project["composition"]["layers"].append(matte)
        project["composition"]["layers"][0]["track_matte"] = {
            "source_layer_id": "matte-source",
            "mode": "color",
        }
        with self.assertRaisesRegex(ValueError, "track_matte.mode"):
            _validate_project(project)

    def test_accepts_valid_track_matte_reference(self):
        project = valid_project()
        matte = dict(project["composition"]["layers"][0])
        matte["id"] = "matte-source"
        project["composition"]["layers"].append(matte)
        project["composition"]["layers"][0]["track_matte"] = {
            "source_layer_id": "matte-source",
            "mode": "alpha",
        }
        _validate_project(project)

    def test_rejects_missing_track_matte_source(self):
        project = valid_project()
        project["composition"]["layers"][0]["track_matte"] = {
            "source_layer_id": "missing",
            "mode": "alpha",
        }
        with self.assertRaisesRegex(ValueError, "different existing layer"):
            _validate_project(project)

    def test_rejects_unknown_track_matte_mode(self):
        project = valid_project()
        matte = dict(project["composition"]["layers"][0])
        matte["id"] = "matte-source"
        project["composition"]["layers"].append(matte)
        project["composition"]["layers"][0]["track_matte"] = {
            "source_layer_id": "matte-source",
            "mode": "color",
        }
        with self.assertRaisesRegex(ValueError, "track_matte.mode"):
            _validate_project(project)

    def test_accepts_valid_alpha_mask(self):
        project = valid_project()
        project["composition"]["layers"][0]["mask"] = {
            "shape": "ellipse",
            "x": 0.0,
            "y": 0.0,
            "width": 60.0,
            "height": 40.0,
            "inverted": False,
            "feather": 12.5,
        }
        _validate_project(project)

    def test_rejects_excessive_mask_feather(self):
        project = valid_project()
        project["composition"]["layers"][0]["mask"] = {
            "shape": "ellipse",
            "x": 0.0,
            "y": 0.0,
            "width": 60.0,
            "height": 40.0,
            "inverted": False,
            "feather": 257.0,
        }
        with self.assertRaisesRegex(ValueError, "mask.feather"):
            _validate_project(project)


    def test_rejects_invalid_alpha_mask_shape(self):
        project = valid_project()
        project["composition"]["layers"][0]["mask"] = {
            "shape": "polygon",
            "x": 0.0,
            "y": 0.0,
            "width": 60.0,
            "height": 40.0,
        }
        with self.assertRaisesRegex(ValueError, "mask.shape"):
            _validate_project(project)

    def test_rejects_non_positive_alpha_mask_size(self):
        project = valid_project()
        project["composition"]["layers"][0]["mask"] = {
            "shape": "rectangle",
            "x": 0.0,
            "y": 0.0,
            "width": 0.0,
            "height": 40.0,
        }
        with self.assertRaisesRegex(ValueError, "mask.width"):
            _validate_project(project)

    def test_accepts_supported_blend_mode(self):
        project = valid_project()
        project["composition"]["layers"][0]["blend_mode"] = "multiply"
        _validate_project(project)

    def test_rejects_unknown_blend_mode(self):
        project = valid_project()
        project["composition"]["layers"][0]["blend_mode"] = "dissolve"
        with self.assertRaisesRegex(ValueError, "blend_mode"):
            _validate_project(project)

    def test_accepts_valid_bezier_motion_path(self):
        project = valid_project()
        project["composition"]["layers"][0]["motion_path"] = {
            "segments": [{
                "start_seconds": 0.0,
                "end_seconds": 2.0,
                "start": {"x": 10.0, "y": 20.0},
                "control1": {"x": 20.0, "y": 80.0},
                "control2": {"x": 80.0, "y": 80.0},
                "end": {"x": 90.0, "y": 20.0},
                "easing": "ease_in_out",
            }]
        }
        _validate_project(project)

    def test_rejects_discontinuous_bezier_motion_path(self):
        project = valid_project()
        project["composition"]["layers"][0]["motion_path"] = {
            "segments": [
                {
                    "start_seconds": 0.0, "end_seconds": 1.0,
                    "start": {"x": 0.0, "y": 0.0},
                    "control1": {"x": 1.0, "y": 1.0},
                    "control2": {"x": 2.0, "y": 1.0},
                    "end": {"x": 3.0, "y": 0.0},
                },
                {
                    "start_seconds": 1.0, "end_seconds": 2.0,
                    "start": {"x": 5.0, "y": 0.0},
                    "control1": {"x": 6.0, "y": 1.0},
                    "control2": {"x": 7.0, "y": 1.0},
                    "end": {"x": 8.0, "y": 0.0},
                },
            ]
        }
        with self.assertRaisesRegex(ValueError, "position-contiguous"):
            _validate_project(project)

    def test_rejects_empty_bezier_motion_path(self):
        project = valid_project()
        project["composition"]["layers"][0]["motion_path"] = {"segments": []}
        with self.assertRaisesRegex(ValueError, "non-empty array"):
            _validate_project(project)


    def test_track_matte_example_is_valid(self):
        repository_root = Path(__file__).resolve().parents[2]
        example_path = repository_root / "examples" / "track-matte.json"
        project = json.loads(example_path.read_text(encoding="utf-8"))
        _validate_project(project)
        self.assertEqual(
            project["composition"]["layers"][1]["track_matte"]["source_layer_id"],
            "matte-ellipse",
        )

    def test_feathered_mask_example_is_valid(self):
        repository_root = Path(__file__).resolve().parents[2]
        example_path = repository_root / "examples" / "feathered-mask.json"
        project = json.loads(example_path.read_text(encoding="utf-8"))
        _validate_project(project)
        self.assertEqual(
            project["composition"]["layers"][1]["mask"]["feather"],
            48,
        )

    def test_first_render_example_is_valid(self):
        repository_root = Path(__file__).resolve().parents[2]
        example_path = repository_root / "examples" / "first-render.json"
        project = json.loads(example_path.read_text(encoding="utf-8"))
        _validate_project(project)
        self.assertTrue(project["composition"]["layers"][0].get("gradient"))
        self.assertTrue(project["composition"]["layers"][0].get("mask"))
        self.assertEqual(project["composition"]["layers"][1].get("blur_radius"), 2.0)


    def test_rejects_unknown_schema_version(self):
        project = valid_project()
        project["schema_version"] = "99.0"
        with self.assertRaisesRegex(ValueError, "schema_version"):
            _validate_project(project)


class LayerOrderingTests(unittest.TestCase):
    def test_reorders_layer_to_requested_stack_index(self):
        project = valid_project()
        project["composition"]["layers"].append(
            {
                **project["composition"]["layers"][0],
                "id": "second",
            }
        )
        _reorder_layer(project, "second", 0)
        self.assertEqual(
            [layer["id"] for layer in project["composition"]["layers"]],
            ["second", "circle"],
        )

    def test_rejects_unknown_layer(self):
        project = valid_project()
        with self.assertRaisesRegex(ValueError, "Layer not found"):
            _reorder_layer(project, "missing", 0)

    def test_rejects_out_of_range_index(self):
        project = valid_project()
        with self.assertRaisesRegex(ValueError, "target_index"):
            _reorder_layer(project, "circle", 1)


class WorkspacePathTests(unittest.TestCase):
    def test_rejects_parent_directory_escape(self):
        with tempfile.TemporaryDirectory() as workspace:
            with patch.dict(os.environ, {"MOTION_ENGINE_WORKSPACE": workspace}):
                with self.assertRaisesRegex(ValueError, "stay inside"):
                    _workspace_path("../outside.json", must_exist=False)

    def test_accepts_relative_path_inside_workspace(self):
        with tempfile.TemporaryDirectory() as workspace:
            with patch.dict(os.environ, {"MOTION_ENGINE_WORKSPACE": workspace}):
                result = _workspace_path("projects/test.json", must_exist=False)
                self.assertTrue(result.is_relative_to(Path(workspace).resolve()))


if __name__ == "__main__":
    unittest.main()
