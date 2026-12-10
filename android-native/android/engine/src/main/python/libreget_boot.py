"""LibreGet Android embedded Python runtime bootstrap."""

import os
import sys
from importlib.machinery import ExtensionFileLoader, ModuleSpec, PathFinder


class NativeLibFinder:
    def __init__(self, libdir):
        self.libdir = libdir

    def find_spec(self, name, path=None, target=None):
        if path is not None or '.' in name:
            return None
        f = os.path.join(self.libdir, f'libpy_{name}.so')
        if not os.path.isfile(f):
            return None
        return ModuleSpec(name, ExtensionFileLoader(name, f), origin=f)

    def invalidate_caches(self):
        pass


def install(libdir=None):
    libdir = libdir or os.environ.get('LIBREGET_ENGINE_LIBDIR')
    if libdir and not any(isinstance(f, NativeLibFinder) for f in sys.meta_path):
        finder = NativeLibFinder(libdir)
        idx = next((i for i, f in enumerate(sys.meta_path) if f is PathFinder), len(sys.meta_path))
        sys.meta_path.insert(idx, finder)
    site_pkg = os.path.join(os.path.dirname(__file__), 'site-packages')
    if os.path.isdir(site_pkg) and site_pkg not in sys.path:
        sys.path.insert(0, site_pkg)
    gdl_dir = os.environ.get('LIBREGET_GALLERYDL')
    if gdl_dir and os.path.isdir(gdl_dir) and gdl_dir not in sys.path:
        sys.path.insert(0, gdl_dir)


def main():
    install()
    import runpy
    runpy.run_path(sys.argv[0], run_name='__main__')


def run_module(mod_name):
    install()
    import runpy
    runpy.run_module(mod_name, run_name='__main__', alter_sys=True)
