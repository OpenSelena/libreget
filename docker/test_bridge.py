"""Offline contract checks. Run with python3 -m unittest discover -s docker."""
import http.client
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import re
import tempfile
import threading
import unittest
from pathlib import Path
from unittest.mock import patch
from urllib.parse import urlencode

import files
import server


class BridgeTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        self.downloads = root / "Downloads"
        self.downloads.mkdir()
        (root / "index.html").write_text("<script>start()</script>")
        for module, name, value in [(server, "ROOT", root), (files, "ROOT", self.downloads),
                                    (files, "IMPORTS", root / "imports")]:
            change = patch.object(module, name, value)
            change.start()
            self.addCleanup(change.stop)

        self.relay = object.__new__(server.Transport)
        self.relay.ready = threading.Event()
        self.relay.events = server.EventLog()
        self.relay.dispatch = lambda cmd, args: {"result": cmd}
        self.http = server.Server(("127.0.0.1", 0), self.relay)
        self.addCleanup(self.http.server_close)
        thread = threading.Thread(target=self.http.serve_forever, args=(.02,), daemon=True)
        thread.start()
        self.addCleanup(self.http.shutdown)

    def request(self, path, body=None, headers=None):
        client = http.client.HTTPConnection(*self.http.server_address, timeout=3)
        self.addCleanup(client.close)
        defaults = {"Host": server.HOST, "Origin": server.ORIGIN, "X-LIBREGET": "1"}
        if isinstance(body, dict):
            defaults["Content-Type"] = "application/json"
            body = json.dumps(body)
        client.request("GET" if body is None else "POST", path, body, defaults | (headers or {}))
        response = client.getresponse()
        self.headers = response.headers
        data = response.read()
        if response.getheader("Content-Type", "").startswith("application/json"):
            data = json.loads(data)
        return response.status, data

    def test_readiness_and_client_routes(self):
        self.assertEqual(self.request("/api/health")[0], 503)
        self.relay.ready.set()
        self.assertEqual(self.request("/api/health"), (200, {"ready": True}))
        self.assertEqual(self.request("/downloads"), (200, b"<script>start()</script>"))
        self.assertEqual(self.request("/_app/missing.js")[0], 404)

    def test_marketplace_keeps_native_installation_disabled(self):
        for cmd in ("list_plugins", "fetch_marketplace_registry"):
            self.assertEqual(self.relay.call(cmd, {}), {"result": cmd})
        for cmd in ("install_plugin_from_registry", "update_plugin"):
            with self.assertRaisesRegex(ValueError, "web.unavailable"):
                self.relay.call(cmd, {"pluginId": "example", "repo": "owner/example"})

    def test_telegram_stream_uses_plugin_listener_and_preserves_ranges(self):
        seen = []

        class Media(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_GET(self):
                seen.append((self.path, self.headers["Range"], self.headers.get("Cookie")))
                self.send_response(206)
                self.send_header("Content-Type", "video/mp4")
                self.send_header("Content-Range", "bytes 1-3/7")
                self.send_header("Content-Length", "3")
                self.end_headers()
                self.wfile.write(b"abc")

        media = ThreadingHTTPServer(("127.0.0.1", 0), Media)
        self.addCleanup(media.server_close)
        threading.Thread(target=media.serve_forever, args=(.02,), daemon=True).start()
        self.addCleanup(media.shutdown)
        self.relay.dispatch = lambda cmd, args: {"result": {"port": media.server_port, "token": "b" * 48}}
        args = {"pluginId": "telegram", "command": "telegram_stream_info", "args": {}}
        info = self.relay.call("plugin_command", args)["result"]
        self.assertEqual(info["base_url"], server.ORIGIN + "/files/telegram")
        target = "/stream/channel/123/4?token=" + info["token"]
        path = "/files/telegram" + target
        self.assertEqual(self.request(path, headers={"Range": "bytes=1-3", "Cookie": "test=1"}), (206, b"abc"))
        self.assertEqual(self.headers["Content-Range"], "bytes 1-3/7")
        self.assertEqual(self.request(path + "&extra=1")[0], 400)
        self.assertEqual(seen, [(target, "bytes=1-3", None)])

    def test_browser_contract(self):
        command = {"cmd": "get_settings"}
        self.assertEqual(self.request("/api/invoke", command), (200, {"result": "get_settings"}))
        for headers in [{"Host": "localhost"}, {"Origin": "null"}, {"X-LIBREGET": ""}]:
            self.assertEqual(self.request("/api/invoke", command, headers)[0], 403)
        self.assertEqual(self.request("/api/invoke", {"cmd": "open_path_default"}),
                         (400, {"error": "web.unavailable"}))

    def test_output_destinations_and_nested_inputs_stay_in_shared_storage(self):
        outside = str(self.downloads.parent / "other")
        for cmd, args in [
            ("tool_save_url", {"dest": outside}),
            ("tool_save_url", {"dest": "../other"}),
            ("tool_audio_clean", {"opts": {"inputs": [outside]}}),
            ("update_settings", {"partial": json.dumps({"download": {"default_output_dir": outside}})}),
        ]:
            self.assertEqual(self.request("/api/invoke", {"cmd": cmd, "args": args}),
                             (400, {"error": "web.invalid_path"}))
        server.validate("tool_save_url", {"dest": str(self.downloads / "image.jpg")})

    def test_gif_ui_options_and_local_file_arguments(self):
        opts = {"inputs": [str(self.downloads / "clip.mp4")]}
        for choice in ("sierra2_4a", "none", "bayer"):
            server.validate("tool_video_gif", {"opts": {**opts, "dither": choice}})
        with self.assertRaisesRegex(ValueError, "web.invalid_request"):
            server.validate("tool_video_gif", {"opts": {**opts, "dither": "unsupported"}})
        with self.assertRaisesRegex(ValueError, "web.invalid_path"):
            server.validate("tool_video_gif", {"opts": {"inputs": ["file:clip.mp4"]}})

    def test_media_titles_are_independent_of_private_data_names(self):
        folder = self.downloads / "Session 1"
        folder.mkdir()
        for name in ("Login tutorial.mp4", "The Secret.mp4", "cookies.txt", "credentials.json"):
            (folder / name).write_bytes(b"fixture")
        self.assertIn({"name": folder.name, "directory": True, "preview": False}, files.listing(self.downloads))
        self.assertEqual([row["name"] for row in files.listing(folder)], ["Login tutorial.mp4", "The Secret.mp4"])
        self.assertEqual(self.request("/files/media?" + urlencode({"path": folder / "The Secret.mp4"}))[0], 200)

    def test_literal_text_does_not_change_file_validation(self):
        text = "/usr/bin/python3"
        for cmd, field, args in [
            ("subtitle_save", "path", {"cues": [{"text": text}]}),
            ("tool_tts_speak", "outputPath", {"opts": {"text": text}}),
            ("tools_save_text", "outputDir", {"content": text}),
        ]:
            server.validate(cmd, {**args, field: str(self.downloads / "result")})
            with self.assertRaisesRegex(ValueError, "web.invalid_path"):
                server.validate(cmd, {**args, field: str(self.downloads.parent / "other")})

    def test_noise_models_can_be_selected_but_not_previewed(self):
        path = self.downloads / "model.rnnn"
        path.write_bytes(b"fixture")
        self.assertEqual(self.request("/files/list")[1]["items"],
                         [{"name": path.name, "directory": False, "preview": False}])
        self.assertEqual(self.request("/files/upload?name=model.rnnn", b"fixture")[0], 200)
        self.assertEqual(self.request("/files/media?" + urlencode({"path": path}))[0], 400)

    def test_browser_commands_are_registered_in_tauri(self):
        library = Path(__file__).resolve().parents[1] / "src-tauri/src/lib.rs"
        handlers = library.read_text().split("tauri::generate_handler![", 1)[1].split("])", 1)[0]
        self.assertFalse(server.COMMANDS.difference(re.findall(r"::(\w+),", handlers)))

    def test_shared_files_and_seek(self):
        path = self.downloads / "two words.txt"
        path.write_bytes(b"012345")
        self.assertEqual(self.request("/files/list")[1]["items"],
                         [{"name": path.name, "directory": False, "preview": True}])
        media = "/files/media?" + urlencode({"path": path})
        self.assertEqual(self.request(media, headers={"Range": "bytes=1-3"}), (206, b"123"))
        self.assertEqual(self.request(media, headers={"Range": "bytes=-2"}), (206, b"45"))
        self.assertEqual(self.request(media, headers={"Range": "bytes=10-"})[0], 416)
        self.assertEqual(self.request("/files/save?name=two+words.txt", {})[0], 409)

    def test_open_downloads_documents_as_attachments_and_keeps_previews_separate(self):
        for name in ("notes #1.pdf", "архив.zip", "metadata.info.json", "chapters.json"):
            path = self.downloads / name
            path.write_bytes(b"test data")
            self.assertIn({"name": name, "directory": False, "preview": False},
                          self.request("/files/list")[1]["items"])
            query = "?" + urlencode({"path": path})
            self.assertEqual(self.request("/files/media" + query)[0], 400)
            self.assertEqual(self.request("/files/open" + query), (200, b"test data"))
            self.assertEqual(self.headers.get_content_type(), "application/octet-stream")
            self.assertEqual(self.headers.get_content_disposition(), "attachment")
            self.assertEqual(self.headers.get_filename(), name)
        path = self.downloads / "notes.txt"
        path.write_bytes(b"preview")
        self.assertEqual(self.request("/files/open?" + urlencode({"path": path})), (200, b"preview"))
        self.assertEqual(self.headers.get_content_type(), "text/plain")
        self.assertIsNone(self.headers.get_content_disposition())
        status, imported = self.request("/files/upload?name=import.pdf", b"temporary")
        self.assertEqual(status, 200)
        self.assertEqual(self.request("/files/open?" + urlencode(imported))[0], 400)

    def test_tool_outputs_from_imports_have_a_persistent_folder(self):
        source = self.request("/files/upload?name=example.png", b"fixture")[1]["path"]
        dirs = []
        for _ in range(2):
            opts = {"inputs": [source], "output_dir": ""}
            self.relay.call("tool_resize", {"opts": opts})
            folder = Path(opts["output_dir"])
            self.assertEqual(folder.parent, self.downloads)
            self.assertTrue(folder.is_dir())
            dirs.append(folder)
        self.assertNotEqual(*dirs)
        for src, out in [(source, str(self.downloads)), (str(self.downloads / "local.png"), "")]:
            opts = {"inputs": [src], "output_dir": out}
            self.relay.call("tool_resize", {"opts": opts})
            self.assertEqual(opts["output_dir"], out)

    def test_matching_resize_inputs_use_independent_destinations(self):
        first, second = [self.request("/files/upload?name=photo.png", data)[1]["path"]
                         for data in (b"first", b"second")]

        def resize(cmd, args):
            opts = args["opts"]
            output = Path(opts["output_dir"]) / "photo-resized.png"
            output.write_bytes(Path(opts["inputs"][0]).read_bytes())
            return {"result": {"outputs": [str(output)], "failed": []}}

        self.relay.dispatch = resize
        args = {"opts": {"inputs": [first, second], "output_dir": ""}}
        result = self.relay.call("tool_resize", args)["result"]
        self.assertEqual([Path(p).read_bytes() for p in result["outputs"]], [b"first", b"second"])
        with self.assertRaisesRegex(ValueError, "web.name_taken"):
            self.relay.call("tool_img_compress", args)
        spaced = self.request("/files/upload?name=photo%20.png", b"third")[1]["path"]
        with self.assertRaisesRegex(ValueError, "web.name_taken"):
            self.relay.call("tool_sticker", {"opts": {"inputs": [first, spaced], "output_dir": ""}})
        self.assertNotEqual(server.output_stem("tool_resize", first), server.output_stem("tool_resize", spaced))

    def test_import_and_conversion_keep_existing_files(self):
        status, data = self.request("/files/upload?name=sample.wav", b"sample")
        self.assertEqual(status, 200)
        source = Path(data["path"])
        self.assertTrue(source.is_relative_to(files.IMPORTS))
        self.assertEqual(source.read_bytes(), b"sample")
        existing = self.downloads / "sample_converted.mp3"
        existing.write_bytes(b"keep")
        options = {"input_path": str(source), "output_path": str(source.parent / existing.name)}
        self.relay.call("plugin_command", {"pluginId": "convert", "command": "convert_file",
                                            "args": {"options": options}})
        self.assertEqual(Path(options["output_path"]), self.downloads / "sample_converted (1).mp3")
        self.assertEqual(existing.read_bytes(), b"keep")

    def test_queue_snapshot_after_container_restart(self):
        queue = {"event": "queue-state-update", "payload": []}
        self.relay.events.append(queue)
        status, batch = self.request("/api/events", {"boot": "previous", "cursor": 42})
        self.assertEqual(status, 200)
        self.assertEqual(batch, {"boot": server.BOOT, "cursor": 1, "events": [queue]})

    def test_suspended_tab_recovers_queue_and_unseen_completions_once(self):
        events = self.relay.events
        queue = {"event": "queue-state-update", "payload": [{"id": 2}]}
        done = {"event": "convert-complete", "payload": {"id": 7}}
        recent = {"event": "download-complete", "payload": {"course_name": "test"}}
        events.append({"event": "convert-complete", "payload": {"id": 6}})
        events.append(done)
        events.append(queue)
        for i in range(400):
            events.append({"event": "convert-progress", "payload": {"id": i + 8}})
        events.append(recent)
        status, batch = self.request("/api/events", {"boot": server.BOOT, "cursor": 1})
        self.assertEqual(status, 200)
        self.assertFalse(batch["lostConversions"])
        self.assertEqual(batch["cursor"], 404)
        self.assertEqual([e for e in batch["events"] if e["event"] != "convert-progress"],
                         [done, queue, recent])
        self.assertEqual(events.poll(None, None)["events"], [queue])
        self.assertEqual(events.poll(403, server.BOOT)["events"], [recent])
        current = {"event": "queue-state-update", "payload": []}
        events.append(current)
        self.assertEqual(events.poll(batch["cursor"], server.BOOT)["events"], [current])
        replay = events.poll(1, server.BOOT)["events"]
        self.assertNotIn(queue, replay)
        self.assertEqual(replay.count(current), 1)

    def test_conversion_history_overflow_is_reported_only_to_affected_tabs(self):
        events = self.relay.events
        for i in range(401):
            events.append({"event": "convert-complete", "payload": {"id": i}})
        self.assertTrue(events.poll(0, server.BOOT)["lostConversions"])
        self.assertFalse(events.poll(1, server.BOOT)["lostConversions"])
