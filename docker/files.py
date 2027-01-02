"""Restricted local picker and seekable assets for the LibreGet web bridge."""
import json
import mimetypes
import os
import re
import secrets
import stat
from contextlib import contextmanager
from pathlib import Path
from urllib.parse import parse_qs, quote, urlsplit


ROOT = Path("/home/desktop/Downloads")
IMPORTS = Path("/tmp/libreget-imports")
LIMIT = 256 * 1024**2
DIR = os.O_DIRECTORY | os.O_NOFOLLOW | os.O_RDONLY
MEDIA = set(("jpg jpeg png bmp webp gif avif ico tif tiff heic mp4 m4v webm mov mkv avi mpg "
             "mpeg flv ogv ts m2ts wmv mp3 m4a ogg oga opus wav flac aac wma aiff weba "
             "vtt srt ass ssa txt md csv").split())
ALLOWED = MEDIA | set("pdf epub docx xlsx pptx odt ods odp rtf json zip 7z rar gz tar bz2 xz torrent rnnn".split())
CONVERT = set("mp4 mkv webm avi mov mp3 wav flac aac ogg opus".split())
PRIVATE = re.compile(r"(?:^|[\W_])(?:cookies?|passwo?rds?|secret|tokens?|credentials?|session|"
                     r"private[-_ ]?key|api[-_ ]?key|auth|oauth|vault|login|keyring|keys?|id_rsa)"
                     r"(?:$|[\W_])", re.I)


def safe_name(name, *, folder=False):
    return (bool(name) and name[0] not in ". " and not name.endswith((" ", "."))
            and not re.search(r'[\x00-\x1f\x7f/\\<>:"|?*\u202a-\u202e\u2066-\u2069]', name)
            and (folder or extension(name) in MEDIA - {"txt", "md", "csv"} or not PRIVATE.search(name))
            and not re.match(r"^(?:nul|aux|con|prn|lpt\d|com\d)(?:\.|$)", name, re.I))


def extension(name):
    return Path(name).suffix.lower()[1:]


@contextmanager
def directory(folder, imported=False):
    """Traverse each component by descriptor. Never follow links out of the selected root."""
    root = IMPORTS if imported else ROOT
    parts = folder.relative_to(root).parts
    if imported and (len(parts) != 1 or not re.fullmatch("[a-f0-9]{32}", parts[0])):
        raise ValueError
    fd = os.open(root, DIR)
    try:
        for component in parts:
            if not safe_name(component, folder=True):
                raise ValueError
            child = os.open(component, DIR, dir_fd=fd)
            os.close(fd)
            fd = child
        yield fd
    finally:
        os.close(fd)


def create_shared_folder(parent, name):
    with directory(parent) as fd:
        # Keep the inherited host ACL effective, as for conversion outputs.
        os.mkdir(name, mode=0o770, dir_fd=fd)
    return parent / name


def listing(folder):
    items = []
    with directory(folder) as fd:
        with os.scandir(fd) as entries:
            for entry in entries:
                try:
                    info = entry.stat(follow_symlinks=False)
                except OSError:
                    continue
                is_dir = stat.S_ISDIR(info.st_mode)
                if not safe_name(entry.name, folder=is_dir):
                    continue
                ext = extension(entry.name)
                if not is_dir and not (stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and ext in ALLOWED):
                    continue
                items.append(dict(name=entry.name, directory=is_dir,
                                  preview=not is_dir and ext in MEDIA))
    return sorted(items, key=lambda row: (not row["directory"], row["name"].casefold()))


def reply(handler, code=200, **data):
    content = json.dumps(data).encode()
    handler.send_response(code)
    handler.send_header("Content-Type", "application/json")
    handler.send_header("Content-Length", str(len(content)))
    handler.end_headers()
    if handler.command != "HEAD":
        handler.wfile.write(content)


def upload(handler, name):
    length = int(handler.headers.get("Content-Length", "-1"))
    if not 0 <= length <= LIMIT:
        return reply(handler, 413, error="web.file_too_large")
    if extension(name) not in ALLOWED:
        raise ValueError
    IMPORTS.mkdir(mode=0o700, exist_ok=True)
    folder = IMPORTS / secrets.token_hex(16)
    with _import_folder(folder) as fd:
        file_fd = os.open(name, os.O_CREAT | os.O_WRONLY | os.O_EXCL | os.O_NOFOLLOW, 0o600, dir_fd=fd)
        try:
            with os.fdopen(file_fd, "wb") as target:
                while length:
                    chunk = handler.rfile.read(min(length, 256 * 1024))
                    if not chunk:
                        raise ValueError
                    target.write(chunk)
                    length -= len(chunk)
        except Exception:
            os.unlink(name, dir_fd=fd)
            raise
    reply(handler, path=str(folder / name))


@contextmanager
def _import_folder(folder):
    root = os.open(IMPORTS, DIR)
    try:
        os.mkdir(folder.name, mode=0o700, dir_fd=root)
        with directory(folder, imported=True) as fd:
            yield fd
    finally:
        os.close(root)


@contextmanager
def conversion_path(folder, name):
    """Reserve a new output name atomically before handing it to the converter."""
    if not safe_name(name) or extension(name) not in CONVERT or not Path(name).stem.endswith("_converted"):
        raise ValueError
    with directory(folder) as fd:
        for i in range(1000):
            candidate = name if not i else f"{Path(name).stem} ({i}){Path(name).suffix}"
            try:
                # Permit an inherited ACL for the host owner on Linux mounts.
                # With no default ACL the container's 077 umask still applies.
                output = os.open(candidate, os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_WRONLY,
                                 0o660, dir_fd=fd)
            except FileExistsError:
                continue
            info = os.fstat(output)
            os.close(output)
            try:
                status = {"accepted": False}
                yield str(folder / candidate), status
            finally:
                if not status["accepted"]:
                    try:
                        current = os.stat(candidate, dir_fd=fd, follow_symlinks=False)
                        if current.st_size == 0 and os.path.samestat(info, current):
                            os.unlink(candidate, dir_fd=fd)
                    except FileNotFoundError:
                        pass
            return
    raise FileExistsError


def stream(handler, path, *, allow_attachment=False):
    ext = extension(path.name)
    attachment = ext not in MEDIA
    if not safe_name(path.name) or ext not in ALLOWED:
        raise ValueError
    if attachment and (not allow_attachment or not path.is_relative_to(ROOT)):
        raise ValueError
    with directory(path.parent, imported=path.is_relative_to(IMPORTS)) as fd:
        flags = os.O_NOFOLLOW | os.O_NONBLOCK | os.O_RDONLY
        raw = os.open(path.name, flags, dir_fd=fd)
    with os.fdopen(raw, "rb") as source:
        info = os.fstat(source.fileno())
        if not stat.S_ISREG(info.st_mode) or info.st_nlink != 1:
            raise ValueError
        size = info.st_size
        start, end = 0, size - 1
        requested = handler.headers.get("Range")
        if requested:
            match = re.fullmatch(r"bytes=(\d{0,19})-(\d{0,19})", requested)
            if match and match[1]:
                start = int(match[1])
                if match[2]:
                    end = min(end, int(match[2]))
            elif match and match[2]:
                start = max(0, size - int(match[2]))
            else:
                start = size
            if start > end:
                handler.send_response(416)
                handler.send_header("Content-Range", f"bytes */{size}")
                handler.send_header("Content-Length", "0")
                handler.end_headers()
                return
        content_type = mimetypes.guess_type(path.name)[0] or "application/octet-stream"
        if attachment:
            content_type = "application/octet-stream"
        elif ext == "vtt":
            content_type = "text/vtt"
        elif ext in {"srt", "ass", "ssa", "txt", "md", "csv"}:
            content_type = "text/plain; charset=utf-8"
        elif ext == "ts":
            content_type = "video/mp2t"
        elif not content_type.startswith(("audio/", "video/", "image/")):
            content_type = "application/octet-stream"
        handler.send_response(206 if requested else 200)
        handler.send_header("Content-Type", content_type)
        if attachment:
            handler.send_header("Content-Disposition", "attachment; filename*=UTF-8''" + quote(path.name))
        handler.send_header("Accept-Ranges", "bytes")
        # The parent also supplies its standard policy and same-origin headers.
        handler.send_header("Content-Security-Policy", "default-src 'none'; media-src 'self'; img-src 'self'; sandbox")
        if requested:
            handler.send_header("Content-Range", f"bytes {start}-{end}/{size}")
        remaining = end - start + 1
        handler.send_header("Content-Length", str(remaining))
        handler.end_headers()
        if handler.command != "HEAD":
            source.seek(start)
            while remaining:
                block = source.read(min(remaining, 256 * 1024))
                if not block:
                    break
                handler.wfile.write(block)
                remaining -= len(block)


def handle(handler):
    """Host, Origin and POST CSRF checks run before this handler."""
    try:
        url = urlsplit(handler.path)
        params = parse_qs(url.query, max_num_fields=4)
        path = Path(params.get("path", [str(ROOT)])[0])
        if handler.command in ("GET", "HEAD"):
            if url.path == "/files/list":
                return reply(handler, items=listing(path))
            if url.path == "/files/media":
                return stream(handler, path)
            if url.path == "/files/open":
                return stream(handler, path, allow_attachment=True)
        if handler.command == "POST":
            name = params.get("name", [""])[0]
            if not safe_name(name, folder=url.path == "/files/mkdir") or len(name.encode()) > 255:
                raise ValueError
            if url.path == "/files/upload":
                return upload(handler, name)
            if url.path == "/files/mkdir":
                return reply(handler, path=str(create_shared_folder(path, name)))
            if url.path == "/files/save":
                with directory(path) as fd:
                    if extension(name) not in ALLOWED:
                        raise ValueError
                    try:
                        os.stat(name, dir_fd=fd, follow_symlinks=False)
                    except FileNotFoundError:
                        pass
                    else:
                        raise FileExistsError
                return reply(handler, path=str(path / name))
        return reply(handler, 404, error="web.invalid_request")
    except (ConnectionError, TimeoutError):
        return
    except FileExistsError:
        return reply(handler, 409, error="web.name_taken")
    except (ValueError, OSError):
        return reply(handler, 400, error="web.invalid_path")
