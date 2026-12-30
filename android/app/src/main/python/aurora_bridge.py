"""Small bridge executed inside Chaquopy's embedded Python interpreter.

The base APK contains no yt-dlp. A verified, read-only pure-Python yt-dlp
zipapp is installed at runtime into app-private storage and imported from
there. No native executable from writable storage is ever exec'd.
"""

import contextlib
import io
import json
import os
import sys
import tempfile
import traceback

_HOME = os.environ.get("HOME") or "."
try:
    _TMP = os.path.join(_HOME, "tmp")
    os.makedirs(_TMP, exist_ok=True)
    tempfile.tempdir = _TMP
    os.environ["TMPDIR"] = _TMP
    os.environ.setdefault("XDG_CACHE_HOME", os.path.join(_HOME, ".cache"))
    os.environ.setdefault("XDG_CONFIG_HOME", os.path.join(_HOME, ".config"))
except Exception:
    pass


def _evict_ytdlp():
    for name in list(sys.modules):
        if name == "yt_dlp" or name.startswith("yt_dlp."):
            del sys.modules[name]


def _ensure_path(archive_path):
    if archive_path not in sys.path:
        sys.path.insert(0, archive_path)


def version(archive_path):
    try:
        _ensure_path(archive_path)
        _evict_ytdlp()
        import yt_dlp.version as yt_version

        return str(yt_version.__version__)
    except BaseException:
        return "ERROR: " + traceback.format_exc(limit=5)
    finally:
        try:
            sys.path.remove(archive_path)
        except ValueError:
            pass


def run_archive(archive_path, args_json):
    args = json.loads(args_json)
    stdout = io.StringIO()
    stderr = io.StringIO()
    code = 1
    old_argv = sys.argv[:]
    try:
        _ensure_path(archive_path)
        _evict_ytdlp()
        sys.argv = ["yt-dlp"] + list(args)
        import yt_dlp

        with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
            try:
                # yt_dlp.main(argv) expects argument list WITHOUT program name.
                result = yt_dlp.main(list(args))
                if result is None:
                    code = 0
                else:
                    code = int(result)
            except SystemExit as exit_error:
                if isinstance(exit_error.code, int):
                    code = exit_error.code
                elif exit_error.code is None:
                    code = 0
                else:
                    stderr.write(str(exit_error.code) + "\n")
                    code = 1
    except BaseException:
        stderr.write(traceback.format_exc())
        code = 1
    finally:
        sys.argv = old_argv
    return json.dumps(
        {
            "code": code,
            "stdout": stdout.getvalue(),
            "stderr": stderr.getvalue(),
        }
    )
