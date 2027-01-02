"""Same-origin browser transport for LibreGet's bundled Tauri main window."""
import base64
import collections
import concurrent.futures
import hashlib
import http.client
import itertools
import json
import mimetypes
import os
import re
import secrets
import socket
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlsplit
import files

BASE = Path(__file__).parent
ROOT = BASE / "static"
PORT = int(os.getenv("LIBREGET_PORT", "17681"))
HOST = "127.0.0.1" if PORT == 80 else f"127.0.0.1:{PORT}"
ORIGIN = "http://" + HOST
HOSTS = {HOST, f"127.0.0.1:{PORT}"}
ORIGINS = {"http://" + host for host in HOSTS}
BOOT = secrets.token_hex(8)
SOCKET = "/tmp/xdg/libreget.sock"
# A new desktop command should never become callable over HTTP by default.
# Native windows, arbitrary downloader arguments, credential export, software
# installation on the host and the relay's own IPC stay private.
COMMANDS = frozenset("""
    get_settings update_settings reset_settings mark_onboarding_complete mark_legal_acknowledged
    get_portable_info check_ytdlp_available
    check_dependencies dependency_archived_versions dependency_variants dependency_install_dir
    detect_platform check_cookie_error cookies_list cookies_accounts_for_url cookies_health
    validate_output_path get_media_formats prefetch_media_info download_from_url playlist_entries
    torrent_contents torrent_playback_readiness pause_download resume_download pause_all_downloads
    resume_all_downloads reorder_queue retry_download remove_download failed_download_leftovers
    update_max_concurrent clear_finished_downloads get_download_log diagnose_download_error
    parse_batch_file get_recovery_items discard_recovery restore_recovery get_download_history
    clear_download_history host_queue_enqueue_external host_queue_report_progress host_queue_report_complete
    channels_list channel_add channel_remove channel_update channel_check_now search_videos
    list_rules save_rules preview_rule_match preflight_batch check_media_changed record_media_snapshot
    yt_templates_list yt_templates_save yt_templates_delete metadata_fetch thumbnails_list thumbnail_save
    subtitles_list subtitles_save subtitles_merge comments_fetch chapters_fetch tools_save_text livechat_fetch
    cancel_generic_download clip_video reencode_video get_hwaccel_info detect_shot_changes waveform_peaks
    subtitle_load subtitle_save compute_silence_map silence_skip_target forget_silence_map
    list_plugins get_loaded_plugin_manifests plugin_command fetch_marketplace_registry get_plugin_i18n
    set_plugin_enabled check_plugin_updates uninstall_plugin
    tool_sponsorblock tool_ryd tool_yt_video_id tool_save_url tool_gallery_status tool_gallery_download
    tool_aria2_status tool_aria2_download tool_manifest_download tool_slideshare tool_calameo
    tool_resize tool_ocr_status tool_ocr_run tool_exif_read tool_exif_strip tool_icon_pack tool_img_dupes
    tool_img_compress tool_img_stitch tool_img_sprite tool_video_compress tool_video_restore tool_video_gif
    tool_video_silence tool_subtitle_convert tool_subtitle_burn tool_audio_clean tool_sticker
    tool_whisper_status tool_whisper_transcribe tool_tts_voices tool_tts_speak tool_srt_translate
    tool_pdf_status tool_pdf_info tool_pdf_merge tool_pdf_split tool_pdf_render tool_pdf_text
    tool_pdf_from_images tool_pdf_compress tool_pdf_sanitize tool_pdf_ocr tool_pdf_office tool_pdf_repair
    tool_pdf_redaction_check tool_pdf_watermark tool_pdf_crop tool_pdf_outline_read tool_pdf_outline_write
    tool_pdf_markdown tool_bili_danmaku_export tool_bili_danmaku_burn tool_tw_emotes tool_tw_chat_replay
    tool_rd_download tool_rd_thread tool_protondb tool_upscale_status tool_upscale_run
    nami_check_python_dependencies nami_load_app_settings nami_save_app_settings
    nami_load_profiles nami_save_profile nami_delete_profile nami_get_history
    nami_run_gallery_dl_download nami_cancel_download nami_reconcile_disk
    nami_delete_history_record nami_pull_creator nami_pull_all_creators
""".split())
DISABLED = "web.unavailable"
MAX_REQUEST = 8 * 1024 * 1024
MAX_REPLY = 64 * 1024 * 1024

def encode(data):
    return json.dumps(data, ensure_ascii=False, separators=(",", ":"), allow_nan=False).encode()

def check_paths(value, name=""):
    if isinstance(value, dict):
        for key, item in value.items():
            check_paths(item, key.lower())
    elif isinstance(value, list):
        for item in value:
            check_paths(item, name)
    elif isinstance(value, str) and value:
        # Subtitle cues, speech, text exports and media labels are literal
        # content even when the first word looks like an absolute path.
        if name in ("text", "content", "caption", "description", "message", "title"):
            return
        # Native commands run in Downloads. Bound absolute paths and parent
        # traversal independently of the spelling of a command's arguments.
        if (value.startswith("/") or ".." in value.split("/")
                or name.endswith(("path", "paths", "dir", "dirs", "directory", "folder", "folders", "file", "files"))
                or name in ("input", "inputs", "output", "outputs", "source", "dest", "destination")):
            if ":" in value.split("/", 1)[0]:
                if value.startswith(("https://", "http://")) and name in ("source", "input"):
                    return
                raise ValueError("web.invalid_path")
            target = (files.ROOT / value).resolve()
            if not any(target.is_relative_to(root) for root in (files.ROOT, files.IMPORTS)):
                raise ValueError("web.invalid_path")

def output_stem(cmd, path):
    stem = Path(path).stem
    if cmd == "tool_sticker":
        # Match the native sanitize_name trim before adding the new extension.
        stem = stem.strip() or "arquivo"
    return stem.casefold()


def has_import(value):
    if isinstance(value, dict):
        return any(has_import(item) for item in value.values())
    if isinstance(value, list):
        return any(has_import(item) for item in value)
    return isinstance(value, str) and value.startswith(str(files.IMPORTS) + "/")


def validate(cmd, args):
    if not isinstance(cmd, str) or not isinstance(args, dict):
        raise ValueError("web.invalid_request")
    if cmd == "subscribe":
        if not re.fullmatch(r"[a-zA-Z0-9_:/.-]{1,128}", args.get("event", "")):
            raise ValueError("web.invalid_request")
        return
    if cmd == "plugin:event|emit" and args.get("event") in (
        "host:queue:external:enqueue", "host:queue:external:complete"
    ):
        check_paths(args)
        return
    if cmd not in COMMANDS:
        raise ValueError(DISABLED)
    if cmd == "tool_video_gif":
        opts = args.get("opts")
        if not isinstance(opts, dict) or opts.get("dither", "sierra2_4a") not in ("sierra2_4a", "bayer", "none"):
            raise ValueError("web.invalid_request")
    if cmd in {"uninstall_plugin", "set_plugin_enabled"}:
        if not re.fullmatch(r"[a-zA-Z0-9_-][a-zA-Z0-9_.-]{0,127}", args.get("pluginId", "")):
            raise ValueError("web.invalid_request")
    if cmd == "update_settings":
        patch = json.loads(args["partial"])
        if not isinstance(patch, dict):
            raise ValueError(DISABLED)
        check_paths(patch)
    if cmd == "download_from_url":
        fmt = args.get("formatId")
        if fmt and not re.fullmatch(r"[\w.+:-]{1,180}", fmt):
            raise ValueError("web.invalid_request")
    check_paths(args)

class EventLog:
    def __init__(self):
        self.changed = threading.Condition()
        self.ring = collections.deque(maxlen=400)
        # A burst of progress events must not evict the only notification
        # that releases a tab waiting for the next file in a batch.
        self.completions = collections.deque(maxlen=400)
        self.last_lost_conversion = 0
        self.revision = 0
        self.queue = None

    def append(self, data):
        with self.changed:
            self.revision += 1
            if data["event"] == "queue-state-update":
                self.queue = data
            if data["event"].endswith("-complete"):
                if len(self.completions) == self.completions.maxlen:
                    index, removed = self.completions[0]
                    if removed["event"] == "convert-complete":
                        self.last_lost_conversion = index
                self.completions.append((self.revision, data))
            self.ring.append((self.revision, data))
            self.changed.notify_all()

    def poll(self, cursor, boot):
        with self.changed:
            if cursor is not None and (type(cursor) is not int or cursor < 0):
                raise ValueError("web.invalid_request")
            if boot != BOOT or cursor is None or cursor > self.revision:
                return dict(boot=BOOT, cursor=self.revision, events=[self.queue] if self.queue else [])
            self.changed.wait_for(lambda: cursor < self.revision, timeout=20)
            batch = []
            if self.ring and cursor < self.ring[0][0] - 1:
                # Only replay completions that fell out of the ring and
                # haven't been seen by this tab. The queue is a full snapshot.
                batch.extend(data for index, data in self.completions if cursor < index < self.ring[0][0])
                if self.queue and not any(data is self.queue for _, data in self.ring):
                    batch.append(self.queue)
            batch.extend(data for index, data in self.ring if index > cursor)
            return dict(boot=BOOT, cursor=self.revision, events=batch,
                        lostConversions=cursor < self.last_lost_conversion)


class Transport:
    telegram_port = None

    def __init__(self):
        self.socket = socket.socket(socket.AF_UNIX)
        Path(SOCKET).unlink(missing_ok=True)
        self.socket.bind(SOCKET)
        self.socket.listen(1)
        self.ready = threading.Event()
        self.lock = threading.Lock()
        self.events = EventLog()
        self.pending = {}
        self.serial = itertools.count(1)
        self.stream = None
        threading.Thread(target=self.receive, daemon=True).start()

    def receive(self):
        conn, _ = self.socket.accept()
        self.stream = conn
        try:
            with conn, conn.makefile("rb") as f:
                while True:
                    line = f.readline(MAX_REPLY + 1)
                    if not line or len(line) > MAX_REPLY:
                        break
                    data = json.loads(line)
                    if data.get("ready"):
                        self.ready.set()
                        print("LibreGet relay ready", flush=True)
                    elif "event" in data:
                        self.events.append(data)
                    else:
                        with self.lock:
                            job = self.pending.pop(data["id"], None)
                        if job is not None:
                            job.set_result(data)
        finally:
            self.ready.clear()
            print("LibreGet relay disconnected", flush=True)
            os._exit(1)

    def call(self, cmd, args):
        validate(cmd, args)
        opts = args.get("opts")
        if (cmd.startswith("tool_") and isinstance(opts, dict)
                and ("output_dir" in opts or cmd == "tool_resize")
                and isinstance(opts.get("output_dir", ""), str)
                and not opts.get("output_dir", "").strip() and has_import(opts)):
            # "Same folder" would strand results next to a temporary upload.
            # Use a fresh shared folder so repeated runs cannot replace files.
            inputs = opts.get("inputs", [])
            if isinstance(inputs, list) and len({output_stem(cmd, p) for p in inputs}) < len(inputs):
                if cmd != "tool_resize":
                    raise ValueError("web.name_taken")
                # Resize may also normalize different extensions to one format.
                # Keep the original result order and isolate each output.
                result = {"outputs": [], "failed": []}
                for path in inputs:
                    folder = files.create_shared_folder(files.ROOT, "LibreGet-" + secrets.token_hex(6))
                    item = dict(opts, inputs=[path], output_dir=str(folder))
                    response = self.dispatch(cmd, dict(args, opts=item))
                    if "error" in response:
                        return response
                    for key in result:
                        result[key].extend(response["result"][key])
                return {"result": result}
            folder = files.create_shared_folder(files.ROOT, "LibreGet-" + secrets.token_hex(6))
            opts["output_dir"] = str(folder)
        if cmd == "plugin_command" and args.get("pluginId") == "telegram" and args.get("command") == "telegram_stream_info":
            reply = self.dispatch(cmd, args)
            if "result" in reply:
                # Only the bundled plugin selects the internal loopback port.
                info = reply["result"]
                self.telegram_port = info["port"]
                info.update(base_url=ORIGIN + "/files/telegram", port=PORT)
            return reply
        if cmd == "plugin_command" and args.get("pluginId") == "convert" and args.get("command") == "convert_file":
            options = args["args"]["options"]
            if options.get("additional_input_args") or options.get("additional_output_args"):
                raise ValueError(DISABLED)
            source = Path(options["input_path"])
            folder = files.ROOT if source.is_relative_to(files.IMPORTS) else source.parent
            with files.conversion_path(folder, Path(options["output_path"]).name) as (output, status):
                options["output_path"] = output
                response = self.dispatch(cmd, args)
                status["accepted"] = "error" not in response
                return response
        return self.dispatch(cmd, args)

    def dispatch(self, cmd, args):
        if not self.ready.wait(10):
            raise TimeoutError
        job = concurrent.futures.Future()
        i = next(self.serial)
        with self.lock:
            if len(self.pending) >= 100:
                raise TimeoutError
            self.pending[i] = job
        try:
            packet = encode(dict(id=i, cmd=cmd, args=args))
            with self.lock:
                self.stream.sendall(packet + b"\n")
            response = job.result(timeout=7200)
            return response
        finally:
            with self.lock:
                self.pending.pop(i, None)


def content_policy(index):
    hashes = " ".join("'sha256-" + base64.b64encode(hashlib.sha256(code).digest()).decode() + "'"
                      for code in re.findall(rb"<script[^>]*>(.*?)</script>", index, re.S) if code)
    return ("default-src 'self'; base-uri 'none'; frame-ancestors 'none'; object-src 'none'; "
           "script-src 'self' 'wasm-unsafe-eval' " + hashes +
           "; connect-src 'self' https:; img-src 'self' data: blob: https:; "
           "font-src 'self' data:; style-src 'self' 'unsafe-inline'; worker-src 'self' blob:; "
           "media-src 'self' blob: https:; frame-src 'self' https://ghbtns.com; form-action 'self'")


class Handler(BaseHTTPRequestHandler):
    server_version = "LibreGet"
    timeout = 40

    def log_message(self, *_):
        pass  # No URLs, filenames, arguments or upstream responses in access logs.

    def end_headers(self):
        self.send_header("Content-Security-Policy", self.server.policy)
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("Cross-Origin-Resource-Policy", "same-origin")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("X-Frame-Options", "DENY")
        if not self.path.startswith("/_app/immutable/"):
            self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def respond(self, obj, status=200, mime="application/json; charset=utf-8"):
        payload = obj if isinstance(obj, bytes) else encode(obj)
        self.send_response(status)
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(payload)

    def telegram_stream(self):
        target = self.path.removeprefix("/files/telegram")
        if self.command not in ("GET", "HEAD") or not re.fullmatch(
            r"/stream/(private|group|channel)/-?[0-9]+/[0-9]+\?token=[0-9a-f]{48}", target
        ):
            return self.respond({}, 400)
        port = self.server.relay.telegram_port
        if not port:
            return self.respond({}, 503)
        # Preserve the plugin's token check and byte ranges. Never follow
        # redirects or pass browser cookies to the native stream server.
        headers = {"Range": self.headers["Range"]} if "Range" in self.headers else {}
        conn = http.client.HTTPConnection("127.0.0.1", port, timeout=60)
        try:
            try:
                conn.request(self.command, target, headers=headers)
                response = conn.getresponse()
            except (OSError, http.client.HTTPException):
                return self.respond({}, 502)
            with response:
                self.send_response(response.status)
                for name in ("Content-Type", "Content-Length", "Content-Range", "Accept-Ranges"):
                    if name in response.headers:
                        self.send_header(name, response.headers[name])
                self.end_headers()
                if self.command == "GET":
                    while chunk := response.read1(128 * 1024):
                        self.wfile.write(chunk)
        except (OSError, http.client.HTTPException):
            self.close_connection = True
        finally:
            conn.close()

    def route(self):
        try:
            path = unquote(urlsplit(self.path).path)
            post = self.command == "POST"
            origin = self.headers.get("Origin")
            site = self.headers.get("Sec-Fetch-Site")
            if (self.headers.get("Host") not in HOSTS or (origin is not None and origin not in ORIGINS)
                or self.headers.get("Transfer-Encoding") or
                (post and (origin is None or self.headers.get("X-LIBREGET") != "1"))
                or ((post or path.startswith("/files/")) and site not in (None, "same-origin", "none"))):
                return self.respond({}, 403)
            if path.startswith("/files/telegram/"):
                return self.telegram_stream()
            if path.startswith("/files/"):
                return files.handle(self)
            if post:
                length = int(self.headers.get("Content-Length", "0"))
                if not 0 < length <= MAX_REQUEST or self.headers.get_content_type() != "application/json":
                    return self.respond({}, 400)
                body = json.loads(self.rfile.read(length))
                if not isinstance(body, dict):
                    raise ValueError("web.invalid_request")
                if path == "/api/invoke":
                    return self.respond(self.server.relay.call(body["cmd"], body.get("args", {})))
                if path == "/api/events":
                    return self.respond(self.server.relay.events.poll(body.get("cursor"), body.get("boot")))
                return self.respond({}, 404)
            if path == "/api/health":
                ok = self.server.relay.ready.is_set()
                return self.respond({"ready": ok}, 200 if ok else 503)
            file = (ROOT / path.lstrip("/")).resolve()
            if not file.is_relative_to(ROOT) or "\x00" in path:
                return self.respond({}, 403)
            if file.is_file():
                mime = mimetypes.guess_type(str(file))[0] or "application/octet-stream"
                if file.suffix in {".js", ".mjs"}:
                    mime = "text/javascript; charset=utf-8"
                return self.respond(file.read_bytes(), 200, mime)
            if path.startswith(("/api/", "/_app/", "/libreget/")) or file.suffix:
                return self.respond({}, 404)
            return self.respond(self.server.index, 200, "text/html; charset=utf-8")
        except (BrokenPipeError, ConnectionResetError):
            return
        except TimeoutError:
            return self.respond({"error":"web.disconnected"}, 503)
        except (TypeError, KeyError, ValueError, RecursionError, OSError) as exc:
            message = str(exc) if type(exc) is ValueError and str(exc).startswith("web.") else "web.invalid_request"
            return self.respond({"error": message}, 400)

    do_GET = do_HEAD = do_POST = route

class Server(ThreadingHTTPServer):
    request_queue_size = 100

    def __init__(self, address, relay):
        super().__init__(address, Handler)
        self.relay = relay
        self.index = (ROOT / "index.html").read_bytes()
        self.policy = content_policy(self.index)


if __name__ == "__main__":
    with Server(("0.0.0.0", 6080), Transport()) as server:
        server.serve_forever()
