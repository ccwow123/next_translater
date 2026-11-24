"""Next Translater 的 MCP 包装：把已有的翻译桥暴露成 AI 助手可直接调用的工具。

设计要点：
- stdio 传输，MCP 客户端加一条配置即可拉起；不碰 Rust 桥，不碰 bridge_client.py。
- 桥会话懒加载并全局复用：第一次调用翻译才启动 exe，之后一直握手复用。
- stdout 是 MCP 协议通道，任何日志只写 stderr，绝不 print 到 stdout。
- 兼容 mcp 1.x（FastMCP）与 mcp 2.x（MCPServer）。

配置（命令行参数优先，环境变量兜底）：
    --exe / BRIDGE_EXE            主程序 exe 路径；不给则按 release → debug → release 顺序探测
    --backend / BRIDGE_BACKEND    后端 id，默认 baidu（先调 list_available_backends 查）
    --from / BRIDGE_FROM          源语言显示名，默认 英文
    --to / BRIDGE_TO              目标语言显示名，默认 中文
    --parallel / BRIDGE_PARALLEL  并发数，默认 3（会被后端 QPS 上限钳制）
    --retry / BRIDGE_RETRY        失败重试，默认 2
    --timeout / BRIDGE_TIMEOUT    整体等待上限秒数，默认 300
    --max-tokens / BRIDGE_MAX_TOKENS    LLM 后端用，默认 4096
    --system / BRIDGE_SYSTEM       附加提示词

MCP 客户端配置示例（stdio）：
    {
      "mcpServers": {
        "next-translater": {
          "command": "python",
          "args": ["E:/Files/next_translater/tools/mcp_bridge.py",
                   "--exe", "E:/Files/next_translater/release/next-translater.exe",
                   "--backend", "baidu", "--from", "英文", "--to", "中文"]
        }
      }
    }
"""

from __future__ import annotations

import argparse
import atexit
import os
import sys
from pathlib import Path
from typing import Any

# mcp 2.x 把 FastMCP 改名为 MCPServer；两者工具装饰器与 run() 接口一致
try:
    from mcp.server.mcpserver import MCPServer as _Server  # type: ignore
except ImportError:  # pragma: no cover - 取决于本机 mcp 版本
    from mcp.server.fastmcp import FastMCP as _Server  # type: ignore

_HERE = Path(__file__).resolve().parent
if str(_HERE) not in sys.path:
    sys.path.insert(0, str(_HERE))

from bridge_client import Bridge, list_backends  # noqa: E402


def _log(msg: str) -> None:
    """调试信息只能走 stderr：stdout 是 MCP 的 JSON-RPC 通道。"""
    print(f"[mcp-bridge] {msg}", file=sys.stderr, flush=True)


def _default_exe() -> str | None:
    root = _HERE.parent
    for rel in (
        "release/next-translater.exe",
        "src-tauri/target/debug/next-translater.exe",
        "src-tauri/target/release/next-translater.exe",
    ):
        p = root / rel
        if p.is_file():
            return str(p)
    return None


def _cli() -> argparse.Namespace:
    p = argparse.ArgumentParser(add_help=False)
    p.add_argument("--exe")
    p.add_argument("--backend")
    p.add_argument("--from", dest="from_lang")
    p.add_argument("--to", dest="to_lang")
    p.add_argument("--parallel", type=int)
    p.add_argument("--retry", type=int)
    p.add_argument("--timeout", type=float)
    p.add_argument("--max-tokens", type=int)
    p.add_argument("--system", default=None)
    args, _ = p.parse_known_args()  # 剩余参数留给 mcp SDK
    return args


class _Config:
    def __init__(self) -> None:
        a = _cli()
        env = os.environ.get
        self.exe: str | None = a.exe or env("BRIDGE_EXE") or _default_exe()
        self.backend: str = a.backend or env("BRIDGE_BACKEND", "baidu")
        self.from_lang: str = a.from_lang or env("BRIDGE_FROM", "英文")
        self.to_lang: str = a.to_lang or env("BRIDGE_TO", "中文")
        self.parallel: int = a.parallel if a.parallel is not None else int(env("BRIDGE_PARALLEL", "3"))
        self.retry: int = a.retry if a.retry is not None else int(env("BRIDGE_RETRY", "2"))
        self.timeout: float = a.timeout if a.timeout is not None else float(env("BRIDGE_TIMEOUT", "300"))
        self.max_tokens: int = a.max_tokens if a.max_tokens is not None else int(env("BRIDGE_MAX_TOKENS", "4096"))
        self.system: str = a.system if a.system is not None else env("BRIDGE_SYSTEM", "")

    def as_dict(self) -> dict[str, Any]:
        return {
            "exe": self.exe,
            "backend": self.backend,
            "from": self.from_lang,
            "to": self.to_lang,
            "parallel": self.parallel,
            "retry": self.retry,
            "timeout": self.timeout,
            "max_tokens": self.max_tokens,
        }


_cfg = _Config()
_bridge: Bridge | None = None
_next_index_value = 0


def _next_index(count: int = 1) -> int:
    global _next_index_value
    start = _next_index_value
    _next_index_value += count
    return start


def _get_bridge() -> Bridge:
    global _bridge
    if _bridge is None:
        if not _cfg.exe:
            raise RuntimeError(
                "Bridge exe not found. Set BRIDGE_EXE or pass --exe with the full path "
                "to next-translater.exe."
            )
        _log(f"starting bridge: {_cfg.exe} backend={_cfg.backend}")
        _bridge = Bridge(
            _cfg.exe,
            backend=_cfg.backend,
            src=_cfg.from_lang,
            dst=_cfg.to_lang,
            parallel=_cfg.parallel,
            retry=_cfg.retry,
            max_tokens=_cfg.max_tokens,
            system=_cfg.system,
            timeout=_cfg.timeout,
        )
        _log(f"handshake ok: parallel={_bridge.info.get('parallel')}")
    return _bridge


def _close_bridge() -> None:
    global _bridge
    if _bridge is not None:
        _log("closing bridge")
        try:
            _bridge.close()
        except Exception as e:  # 退出清理，失败不影响主流程
            _log(f"close failed: {e!r}")
        _bridge = None


atexit.register(_close_bridge)

server = _Server(
    "next-translater",
    instructions=(
        "Translation service backed by the local Next Translater app. "
        "Call list_available_backends first to check which backends have credentials, "
        "then translate or translate_batch. You do NOT need to split files by format: "
        "pass the text segments directly; keep any format markers inside each segment."
    ),
)


@server.tool()
def list_available_backends() -> list[dict[str, Any]]:
    """List configured translation backends. `ready: true` means credentials are present.

    Call this before translating so you don't pick a backend without a key.
    """
    if not _cfg.exe:
        raise RuntimeError("Bridge exe not found. Set BRIDGE_EXE or pass --exe.")
    return list_backends(_cfg.exe)


@server.tool()
def translate(text: str, ctx: str = "") -> str:
    """Translate one text segment and return the translation.

    Args:
        text: The text to translate. Keep inline markers (tags, placeholders) as-is.
        ctx: Optional surrounding original text, used only to understand references;
             it is appended to the system prompt and is NOT translated.
    """
    b = _get_bridge()
    idx = _next_index()
    b.submit(idx, text, ctx=ctx)
    texts, errors = b.wait_all()
    if idx in errors:
        raise RuntimeError(f"translation failed: {errors[idx]}")
    return texts.get(idx, "")


@server.tool()
def translate_batch(texts: list[str], ctxs: list[str] | None = None) -> dict[str, Any]:
    """Translate many segments in one batch, preserving input order.

    Uses the bridge's async pipeline internally, so it keeps the same parallelism as
    translating them one by one but avoids repeated round trips.

    Args:
        texts: Segments to translate, in order. Paragraph-level granularity is recommended.
        ctxs: Optional previous-segment original text for each index (same length as texts).

    Returns:
        {"translated": [...], "errors": {"<index>": "<message>"}}.
        Failed segments keep their original text in `translated` and appear in `errors`.
    """
    if not texts:
        return {"translated": [], "errors": {}}
    if ctxs is not None and len(ctxs) != len(texts):
        raise ValueError("ctxs must have the same length as texts")
    b = _get_bridge()
    base = _next_index(len(texts))
    for j, text in enumerate(texts):
        b.submit(base + j, text, ctx=ctxs[j] if ctxs else "")
    out, errors = b.wait_all()
    translated = [out.get(base + j, texts[j]) for j in range(len(texts))]
    err_map = {str(j): errors[base + j] for j in range(len(texts)) if base + j in errors}
    if err_map:
        _log(f"batch had {len(err_map)} failed segment(s)")
    return {"translated": translated, "errors": err_map}


@server.tool()
def bridge_info() -> dict[str, Any]:
    """Show the current bridge configuration and handshake info (no side effects)."""
    return {"configured": _cfg.as_dict(), "session": dict(_bridge.info) if _bridge else None}


@server.tool()
def reconfigure(
    backend: str | None = None,
    source_lang: str | None = None,
    target_lang: str | None = None,
    parallel: int | None = None,
    system: str | None = None,
) -> dict[str, Any]:
    """Switch backend / languages mid-session. Closes the current bridge and re-handshakes.

    Pass only the fields you want to change; omitted fields keep their current values.
    """
    _close_bridge()
    if backend is not None:
        _cfg.backend = backend
    if source_lang is not None:
        _cfg.from_lang = source_lang
    if target_lang is not None:
        _cfg.to_lang = target_lang
    if parallel is not None:
        _cfg.parallel = parallel
    if system is not None:
        _cfg.system = system
    return dict(_get_bridge().info)


@server.tool()
def close_bridge() -> str:
    """Close the bridge process. It starts again automatically on the next translate."""
    _close_bridge()
    return "closed"


if __name__ == "__main__":
    _log("MCP server starting (stdio)")
    server.run(transport="stdio")
