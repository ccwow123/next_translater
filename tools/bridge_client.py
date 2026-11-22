"""对外调用桥的 Python 客户端。

桥 = 主程序内置（`next-translater.exe --bridge`），不需要单独编译，App 开着关着都能跑。

设计要点：
- 段落级：一次发一整段，质量与 App 内批量一致。
- 乱序回包：发出去就不等，reader 线程按 index 归位。
- 密钥不过管道：只传后端 id，桥自己解密配置。
- **单一读线程**：所有回包由同一个线程读并分发，避免多读者抢同一管道导致死锁。

用法：
    with Bridge(EXE, backend="custom:智谱", src="英文", dst="中文") as b:
        for i, para in enumerate(paragraphs):
            b.submit(i, para)
        texts, errors = b.wait_all()
"""

from __future__ import annotations

import json
import subprocess
import threading

# 桥模式的命令行开关，客户端内部自动带上
BRIDGE_FLAG = "--bridge"


class BridgeError(RuntimeError):
    """桥不可用、握手失败或超时。"""


class Bridge:
    def __init__(
        self,
        exe: str,
        backend: str,
        src: str,
        dst: str,
        parallel: int = 3,
        retry: int = 2,
        max_tokens: int = 4096,
        system: str = "",
        timeout: float = 300.0,
    ) -> None:
        self._p = subprocess.Popen(
            [exe, BRIDGE_FLAG],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            bufsize=1,  # 行缓冲；桥每行也 flush，双保险
        )
        self._next_id = 0
        self._lock = threading.Lock()
        self._cv = threading.Condition(self._lock)
        # 翻译回包：index -> 译文 / 错误
        self._texts: dict[int, str] = {}
        self._errors: dict[int, str] = {}
        self._submitted = 0
        # 控制回包：id -> 整条消息
        self._control: dict[int, dict] = {}
        self._dead = False
        self._stderr_tail = ""
        self._timeout = timeout

        self._reader = threading.Thread(target=self._read_loop, daemon=True)
        self._reader.start()

        resp = self._request(
            op="hello",
            backend=backend,
            **{"from": src},
            to=dst,
            parallel=parallel,
            retry=retry,
            max_tokens=max_tokens,
            system=system,
        )
        if not resp.get("ok"):
            raise BridgeError(resp.get("error", "握手失败"))
        self._handshake = resp

    # ── 内部 ──────────────────────────────────────────────

    def _send(self, payload: dict) -> int:
        self._next_id += 1
        payload["id"] = self._next_id
        assert self._p.stdin is not None
        self._p.stdin.write(json.dumps(payload, ensure_ascii=False) + "\n")
        self._p.stdin.flush()
        return self._next_id

    def _read_loop(self) -> None:
        """唯一的读线程：把回包按有无 index 分发到两个桶。"""
        assert self._p.stdout is not None
        try:
            for line in self._p.stdout:
                if not line.strip():
                    continue
                try:
                    msg = json.loads(line)
                except json.JSONDecodeError:
                    continue
                with self._cv:
                    idx = msg.get("index")
                    if idx is not None:
                        if msg.get("ok"):
                            self._texts[idx] = msg.get("text", "")
                        else:
                            self._errors[idx] = msg.get("error", "未知错误")
                    else:
                        rid = msg.get("id")
                        if rid is not None:
                            self._control[rid] = msg
                    self._cv.notify_all()
        finally:
            # 进程退出/管道关闭：唤醒所有等待者，让它们看到缺项而不是永久阻塞
            if self._p.stderr is not None:
                try:
                    self._stderr_tail = self._p.stderr.read() or ""
                except Exception:
                    pass
            with self._cv:
                self._dead = True
                self._cv.notify_all()

    def _request(self, **payload) -> dict:
        """同步控制请求（hello / backends / done）。"""
        rid = self._send(payload)
        with self._cv:
            ready = lambda: rid in self._control or self._dead
            if not self._cv.wait_for(ready, timeout=self._timeout):
                raise BridgeError(f"控制请求超时: {payload.get('op')}")
            if rid not in self._control:
                raise BridgeError(f"桥进程已退出: {self._stderr_tail.strip()}")
            return self._control.pop(rid)

    # ── 对外 ──────────────────────────────────────────────

    @property
    def info(self) -> dict:
        return dict(self._handshake)

    def submit(self, index: int, text: str, ctx: str = "") -> None:
        """发出去就不等；回包由 reader 线程按 index 归位。"""
        with self._cv:
            self._submitted += 1
        self._send({"op": "translate", "index": index, "text": text, "ctx": ctx})

    def wait_all(self) -> tuple[dict[int, str], dict[int, str]]:
        """等到所有已提交段落都有结果（成功或失败），返回 (译文, 错误)。"""
        with self._cv:
            done = lambda: len(self._texts) + len(self._errors) >= self._submitted
            if not self._cv.wait_for(done, timeout=self._timeout):
                got = len(self._texts) + len(self._errors)
                raise BridgeError(
                    f"等待超时：已提交 {self._submitted}，收到 {got}"
                    + (f"；桥已退出: {self._stderr_tail.strip()}" if self._dead else "")
                )
            return dict(self._texts), dict(self._errors)

    def close(self) -> None:
        try:
            if self._p.poll() is None and not self._dead:
                self._request(op="done")
        except Exception:
            pass
        finally:
            if self._p.stdin is not None:
                try:
                    self._p.stdin.close()
                except Exception:
                    pass
            try:
                self._p.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self._p.kill()

    def __enter__(self) -> "Bridge":
        return self

    def __exit__(self, *exc) -> None:
        self.close()


def list_backends(exe: str, timeout: float = 30.0) -> list[dict]:
    """开工前自检：哪些后端可用（ready=True 表示凭据齐全）。"""
    p = subprocess.Popen(
        [exe, BRIDGE_FLAG], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        stderr=subprocess.PIPE, text=True, encoding="utf-8", bufsize=1,
    )
    try:
        assert p.stdin is not None and p.stdout is not None
        p.stdin.write(json.dumps({"id": 1, "op": "backends"}) + "\n")
        p.stdin.flush()
        line = p.stdout.readline()
        if not line:
            return []
        return json.loads(line).get("backends", [])
    finally:
        try:
            if p.stdin is not None:
                p.stdin.close()
        except Exception:
            pass
        try:
            p.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            p.kill()
