"""Finds the keyboard's command channel in Windows and passes 64 byte feature reports to and fro.

Only what the installer needs. Finding the keyboard sends nothing to it.
"""
import ctypes as c
from ctypes import wintypes as w

# Page, usage and the 64 byte feature report are as the keyboard's own descriptor has them (0x1c6e4 in its program).
VENDOR, EVEREST_MAX, COMMAND_PAGE, COMMAND_USAGE = 0x3282, 0x0001, 0xFF00, 1
READ_WRITE, SHARED, OPEN_EXISTING = 0xC0000000, 3, 3
PRESENT_INTERFACES = 0x12
NOWHERE = c.c_void_p(-1).value

hid = c.WinDLL("hid", use_last_error=True)
setup = c.WinDLL("setupapi", use_last_error=True)
kernel = c.WinDLL("kernel32", use_last_error=True)


class Guid(c.Structure):
    _fields_ = [("bytes", c.c_ubyte * 16)]


class Interface(c.Structure):
    _fields_ = [("size", w.DWORD), ("kind", Guid), ("flags", w.DWORD), ("spare", c.c_void_p)]


class Attributes(c.Structure):
    _fields_ = [("size", w.ULONG), ("vendor", w.USHORT), ("product", w.USHORT), ("version", w.USHORT)]


class Caps(c.Structure):
    _fields_ = [("usage", w.USHORT), ("page", w.USHORT), ("into", w.USHORT), ("out", w.USHORT), ("feature", w.USHORT), ("rest", w.USHORT * 27)]


def declare(function, result, *arguments):
    function.restype, function.argtypes = result, arguments


declare(hid.HidD_GetHidGuid, None, c.POINTER(Guid))
declare(hid.HidD_GetAttributes, c.c_ubyte, w.HANDLE, c.POINTER(Attributes))
declare(hid.HidD_GetPreparsedData, c.c_ubyte, w.HANDLE, c.POINTER(c.c_void_p))
declare(hid.HidD_FreePreparsedData, c.c_ubyte, c.c_void_p)
declare(hid.HidP_GetCaps, c.c_long, c.c_void_p, c.POINTER(Caps))
declare(hid.HidD_SetFeature, c.c_ubyte, w.HANDLE, c.c_void_p, w.ULONG)
declare(hid.HidD_GetFeature, c.c_ubyte, w.HANDLE, c.c_void_p, w.ULONG)
declare(setup.SetupDiGetClassDevsW, c.c_void_p, c.POINTER(Guid), w.LPCWSTR, w.HWND, w.DWORD)
declare(setup.SetupDiEnumDeviceInterfaces, w.BOOL, c.c_void_p, c.c_void_p, c.POINTER(Guid), w.DWORD, c.POINTER(Interface))
declare(setup.SetupDiGetDeviceInterfaceDetailW, w.BOOL, c.c_void_p, c.POINTER(Interface), c.c_void_p, w.DWORD, c.POINTER(w.DWORD), c.c_void_p)
declare(setup.SetupDiDestroyDeviceInfoList, w.BOOL, c.c_void_p)
declare(kernel.CreateFileW, w.HANDLE, w.LPCWSTR, w.DWORD, w.DWORD, c.c_void_p, w.DWORD, w.DWORD, w.HANDLE)
declare(kernel.CloseHandle, w.BOOL, w.HANDLE)


def paths():
    """The Windows names of all connected HID devices."""
    guid, found = Guid(), []
    hid.HidD_GetHidGuid(c.byref(guid))
    devices = setup.SetupDiGetClassDevsW(c.byref(guid), None, None, PRESENT_INTERFACES)
    if devices in (None, NOWHERE):
        raise OSError("Windows gives no list of devices.")
    one = Interface(size=c.sizeof(Interface))
    while setup.SetupDiEnumDeviceInterfaces(devices, None, c.byref(guid), len(found), c.byref(one)):
        need = w.DWORD()
        setup.SetupDiGetDeviceInterfaceDetailW(devices, c.byref(one), None, 0, c.byref(need), None)
        detail = c.create_string_buffer(need.value)
        w.DWORD.from_buffer(detail).value = 8 if c.sizeof(c.c_void_p) == 8 else 6
        if not setup.SetupDiGetDeviceInterfaceDetailW(devices, c.byref(one), detail, need, None, None):
            raise c.WinError(c.get_last_error())
        found.append(c.wstring_at(c.addressof(detail) + 4))
    setup.SetupDiDestroyDeviceInfoList(devices)
    return found


def describe(path):
    """(vendor, product, usage page, usage, feature report length), or None if Windows will not say."""
    handle = kernel.CreateFileW(path, 0, SHARED, None, OPEN_EXISTING, 0, None)
    if handle in (None, NOWHERE):
        return None
    try:
        who, parsed, caps = Attributes(size=c.sizeof(Attributes)), c.c_void_p(), Caps()
        if not hid.HidD_GetAttributes(handle, c.byref(who)) or not hid.HidD_GetPreparsedData(handle, c.byref(parsed)):
            return None
        hid.HidP_GetCaps(parsed, c.byref(caps))
        hid.HidD_FreePreparsedData(parsed)
        return who.vendor, who.product, caps.page, caps.usage, caps.feature
    finally:
        kernel.CloseHandle(handle)


class Channel:
    """The keyboard's command channel. There must be exactly one."""

    def __init__(self):
        name = f"vid_{VENDOR:04x}&pid_{EVEREST_MAX:04x}"
        want = (VENDOR, EVEREST_MAX, COMMAND_PAGE, COMMAND_USAGE, 65)
        found = [p for p in paths() if name in p.lower() and describe(p) == want]
        if len(found) != 1:
            raise OSError(f"{len(found)} keyboards found, there must be exactly one.")
        self.handle = kernel.CreateFileW(found[0], READ_WRITE, SHARED, None, OPEN_EXISTING, 0, None)
        if self.handle in (None, NOWHERE):
            raise c.WinError(c.get_last_error())

    def put(self, data):
        report = c.create_string_buffer(b"\0" + data.ljust(64, b"\0"), 65)
        if not hid.HidD_SetFeature(self.handle, report, 65):
            raise c.WinError(c.get_last_error())

    def get(self):
        report = c.create_string_buffer(65)
        if not hid.HidD_GetFeature(self.handle, report, 65):
            raise c.WinError(c.get_last_error())
        return report.raw[1:]

    def close(self):
        kernel.CloseHandle(self.handle)
