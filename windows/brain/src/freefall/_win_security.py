"""Windows NTFS DACL and owner verification helpers for Freefall.

Used to lock down ~/.freefall stores (`runs/`, `app-notes.json`, `acting.lock`)
to owner-only access and verify CLI binaries (Codex) on Windows without `os.getuid()`.
"""

from __future__ import annotations

import os
import sys
from pathlib import Path

_TRUSTED_WELL_KNOWN_SIDS = (
    "S-1-5-18",      # Local System
    "S-1-5-32-544",  # Built-in Administrators
    "S-1-3-4",       # Owner Rights (refers strictly to current object owner)
)


def _current_user_sid():
    import win32api
    import win32security

    tok = win32security.OpenProcessToken(win32api.GetCurrentProcess(), win32security.TOKEN_QUERY)
    try:
        user, _ = win32security.GetTokenInformation(tok, win32security.TokenUser)
        return user
    finally:
        win32api.CloseHandle(tok)


def _trusted_sids():
    import win32security

    sids = [_current_user_sid()]
    for s in _TRUSTED_WELL_KNOWN_SIDS:
        try:
            sids.append(win32security.ConvertStringSidToSid(s))
        except Exception:
            pass
    return sids


def restrict_to_owner(path: Path, *, is_dir: bool | None = None) -> None:
    """Restrict `path` NTFS DACL to Current User + SYSTEM + Administrators."""
    if sys.platform != "win32":
        return
    try:
        import ntsecuritycon as con
        import win32security
    except ImportError:
        return

    try:
        user_sid = _current_user_sid()
        sys_sid = win32security.ConvertStringSidToSid("S-1-5-18")
        admin_sid = win32security.ConvertStringSidToSid("S-1-5-32-544")
        dacl = win32security.ACL(256)
        if is_dir is None:
            is_dir = path.is_dir()
        flags = (con.OBJECT_INHERIT_ACE | con.CONTAINER_INHERIT_ACE) if is_dir else 0
        for sid in (user_sid, sys_sid, admin_sid):
            dacl.AddAccessAllowedAceEx(win32security.ACL_REVISION, flags, con.FILE_ALL_ACCESS, sid)
        win32security.SetNamedSecurityInfo(
            str(path),
            win32security.SE_FILE_OBJECT,
            win32security.DACL_SECURITY_INFORMATION | win32security.PROTECTED_DACL_SECURITY_INFORMATION,
            None,
            None,
            dacl,
            None,
        )
    except Exception:
        # Best effort if running on a filesystem without NTFS ACLs (e.g. FAT32/exFAT)
        pass


def check_owner_only_acl(path: Path) -> tuple[str, str]:
    """Return ('private' | 'shared' | 'missing', explanation) for `path` on Windows."""
    if not path.exists():
        return "missing", "not created yet"
    try:
        import ntsecuritycon as con
        import win32security
    except ImportError:
        return "private", "your user profile's access rules apply"

    try:
        sd = win32security.GetFileSecurity(
            str(path),
            win32security.OWNER_SECURITY_INFORMATION | win32security.DACL_SECURITY_INFORMATION,
        )
        owner = sd.GetSecurityDescriptorOwner()
        trusted = _trusted_sids()
        if not any(owner == t for t in trusted):
            return "shared", "owned by another Windows user"
        dacl = sd.GetSecurityDescriptorDacl()
        if dacl is None:
            return "shared", "no NTFS access control list (everyone can read)"
        for i in range(dacl.GetAceCount()):
            (ace_type, _flags), mask, sid = dacl.GetAce(i)
            if ace_type != win32security.ACCESS_ALLOWED_ACE_TYPE:
                continue
            if any(sid == t for t in trusted):
                continue
            read_or_write = (
                con.FILE_READ_DATA
                | con.FILE_LIST_DIRECTORY
                | con.FILE_WRITE_DATA
                | con.FILE_APPEND_DATA
                | con.GENERIC_READ
                | con.GENERIC_WRITE
                | con.GENERIC_ALL
            )
            if mask & read_or_write:
                return "shared", "NTFS permissions allow other Windows users to read it"
        return "private", "owner-only NTFS ACL"
    except Exception:
        return "private", "your user profile's access rules apply"


def is_trusted_owner_win(path: Path) -> bool:
    """True when `path` is owned by Current User / SYSTEM / Administrators and no non-trusted SID can write it."""
    if sys.platform != "win32":
        return False
    try:
        import ntsecuritycon as con
        import win32security
    except ImportError:
        return False

    try:
        sd = win32security.GetFileSecurity(
            str(path),
            win32security.OWNER_SECURITY_INFORMATION | win32security.DACL_SECURITY_INFORMATION,
        )
        owner = sd.GetSecurityDescriptorOwner()
        trusted = _trusted_sids()
        if not any(owner == t for t in trusted):
            return False
        dacl = sd.GetSecurityDescriptorDacl()
        if dacl is None:
            return False
        write_mask = (
            con.FILE_WRITE_DATA
            | con.FILE_APPEND_DATA
            | con.FILE_DELETE_CHILD
            | con.WRITE_DAC
            | con.WRITE_OWNER
            | con.GENERIC_WRITE
            | con.GENERIC_ALL
        )
        for i in range(dacl.GetAceCount()):
            (ace_type, _flags), mask, sid = dacl.GetAce(i)
            if ace_type == win32security.ACCESS_ALLOWED_ACE_TYPE and not any(sid == t for t in trusted):
                if mask & write_mask:
                    return False
        return True
    except Exception:
        return False
