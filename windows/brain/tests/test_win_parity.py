"""Windows parity and NTFS security ACL tests for the ported Freefall brain."""

from __future__ import annotations

import sys
import tempfile
from pathlib import Path

from freefall import datadir
from freefall._win_security import check_owner_only_acl, is_trusted_owner_win, restrict_to_owner
from freefall.audio import local_speech
from freefall.live.agent import live_prompt
from freefall.live.resolve import match_ax
from freefall.providers.gemini_computer_use import action_to_lines
from freefall.safety.gate import FAST_INPUT_ROLES


def test_fast_input_roles_include_winax_field():
    assert "field" in FAST_INPUT_ROLES
    assert "search_field" in FAST_INPUT_ROLES
    assert "document" not in FAST_INPUT_ROLES
    assert "combobox" not in FAST_INPUT_ROLES


def test_live_resolve_matches_winax_roles():
    candidates = [
        {"n": 1, "role": "field", "title": "Search", "x": 10, "y": 20, "w": 200, "h": 30},
        {"n": 2, "role": "button", "title": "Submit", "x": 220, "y": 20, "w": 80, "h": 30},
    ]
    hit_field = match_ax("search field", candidates)
    assert hit_field is not None and hit_field[0]["n"] == 1
    hit_btn = match_ax("submit button", candidates)
    assert hit_btn is not None and hit_btn[0]["n"] == 2


def test_live_prompt_and_gemini_respect_platform():
    p_win = live_prompt("windows")
    assert "Windows PC" in p_win and "ctrl+a" in p_win
    p_mac = live_prompt("macos")
    assert "Mac" in p_mac and "cmd+a" in p_mac
    lines_win = action_to_lines(
        "type_text_at",
        {"x": 500, "y": 500, "text": "hi", "clear_before_typing": True},
        width=1000,
        height=1000,
        platform="windows",
    )
    assert "press ctrl+a" in lines_win
    key_win = action_to_lines("press_key", {"key": "backspace"}, width=1000, height=1000, platform="windows")
    assert key_win == ["press backspace"]


def test_local_speech_language_does_not_crash():
    lang = local_speech.language(("en", "fr", "de"))
    assert lang in ("en", "fr", "de")


def test_windows_ntfs_acl_enforcement():
    if sys.platform != "win32":
        return
    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp) / "private_dir"
        d.mkdir()
        restrict_to_owner(d, is_dir=True)
        privacy, reason = check_owner_only_acl(d)
        assert privacy == "private", reason
        assert is_trusted_owner_win(d)
        f = d / "secret.json"
        f.write_text("{}", encoding="utf-8")
        restrict_to_owner(f, is_dir=False)
        assert check_owner_only_acl(f)[0] == "private"
        assert is_trusted_owner_win(f)
        rep = "\n".join(datadir.report(d))
        assert "private" in rep
