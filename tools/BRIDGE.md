# 对外接入说明

本程序有两种接入方式，共用同一套翻译内核（并发、超时、重试、密钥解密完全一致）：

| 方式 | 给谁用 | 需要写代码吗 | 本文档章节 |
|---|---|---|---|
| **MCP**（推荐） | AI 助手（CodeBuddy / Claude 等） | 不用，复制配置后直接说话 | 见下方「MCP 接入」 |
| 翻译桥（`--bridge`） | 自己写程序/脚本 | 要，按协议收发 JSON | 见下方「翻译桥协议」 |

密钥始终留在本机配置里，两种方式都不经过通信管道。

---

## MCP 接入（推荐）

程序内置 MCP 服务，运行时**不需要 Python、不需要额外脚本**——exe 本身就是服务。

### 接入步骤

1. 打开本程序 → 设置 → Agent 接口，点「复制 MCP 配置」
2. 把复制到的内容粘贴到 AI 助手的 MCP 配置文件（若已有 `mcpServers`，把 `next-translater` 一项合并进去）
3. 重启 AI 助手
4. 之后直接说"把这几段翻成中文"即可

配置片段长这样（路径由程序按真实安装位置填好，不用手改）：

```json
{
  "mcpServers": {
    "next-translater": {
      "command": "E:\\Files\\next_translater\\release\\next-translater.exe",
      "args": ["--mcp"]
    }
  }
}
```

后端、源/目标语言默认沿用软件里已保存的配置，配置片段里不用写。要换就在对话里说"改用 XX 翻译"，`reconfigure` 工具会处理。

### 提供的工具

| 工具 | 作用 |
|---|---|
| `list_available_backends` | 查哪些后端填了密钥，并附带当前配置与真实并发 |
| `translate(text, ctx?)` | 翻一段文字；`ctx` 是仅供参考的上文，不会被翻译 |
| `translate_batch(texts, ctxs?)` | 批量翻，保持输入顺序与并发 |
| `reconfigure` | 对话中切换后端 / 语言 / 并发 |

### 注意事项

- **格式自己保护**：传进去的是文本段，Markdown 的 `#`、JSON 的括号等标记必须留在段内，别把结构化文件拆散。
- **开工前先查后端**：调一次 `list_available_backends`，`ready: true` 才说明该后端填了密钥。
- 回包是乱序并发的，`translate_batch` 内部已按输入顺序归位，失败段保留原文并在 `errors` 里记录。

---

# 翻译桥协议（给 agent / 外部程序用）

一句话：**这是一个「字符串进、字符串出」的翻译服务。它不读文件、不写文件、不判断任何格式。**

你要翻一个文件，流程是：

1. 自己把文件拆成若干段文字
2. 每段发一次 `translate`
3. 收到译文后自己拼回文件

格式能不能保住，完全取决于你（外部程序）拆得对不对、拼得对不对。桥只保证「发什么就翻什么，按序号还给你」。

---

## 1. 准备

桥内置于主程序，**不需要单独编译**，也**不需要先打开翻译器窗口**——它和界面是同一个 exe 的两种工作模式。翻译器开着、关着、最小化到托盘，都不影响桥。

启动方式：在 exe 路径后面加 `--bridge` 参数，通过管道通信：

```
"C:\...\next-translater.exe" --bridge
```

exe 的真实位置随分发方式不同：

| 场景 | 位置 |
|---|---|
| 便携版 | 你放置 exe 的任意目录（如 `release\next-translater.exe`） |
| 开发版 | `src-tauri\target\debug\next-translater.exe` |

翻译器**设置 → Agent 接口**里会显示当前 exe 的完整路径和现成的启动命令，直接复制即可。

**必须通过管道通信**，不要直接双击运行（stdin 不是管道会立刻 EOF 退出）。

---

## 2. 通信方式

- 一行一个 JSON（JSON Lines）
- 你往它的 stdin 写，它往 stdout 回
- **回包顺序和你的发送顺序无关**，靠 `index` 归位
- stdin 关闭（EOF）它自动退出，不留孤儿进程

---

## 3. 协议

### 3.1 握手（必须先做，只做一次）

```json
{"id":1,"op":"hello","backend":"baidu","from":"英文","to":"中文"}
```

回包：

```json
{"id":1,"ok":true,"protocol":1,"backend":"百度翻译","from":"英文","to":"中文",
 "parallel":1,"quota_api":true,"timeout":180}
```

| 字段 | 必填 | 说明 |
|---|---|---|
| `backend` | 是 | 后端 id，见 §4 |
| `from` / `to` | 是 | **中文显示名**，如 `"英文"` `"中文"` `"日文"` `"自动检测"`。也可以传 `"en"` `"zh"` 这类代码，桥会归一 |
| `parallel` | 否 | 并发数，默认 3。会被钳制到后端官方上限：**百度最多 10**（认证后官方 QPS=10）；腾讯云 / 阿里云 / 彩云小译固定 1（官方 QPS 未核实，保守串行）；OpenAI 平台不限 |
| `retry` | 否 | 失败重试次数，默认 2 |
| `max_tokens` | 否 | LLM 后端用，默认 4096 |
| `system` | 否 | 附加提示词（追加在内置要求之后） |
| `timeout` | 否 | 单段请求总超时秒数，默认 180，下限 10 |
| `pending` | 否 | 在飞段数上限（背压），默认 `max(parallel×4, 8)` |

回包里的 `parallel` 是**真实并发**，`quota_api` 为 `true` 说明后端按调用计费。

### 3.2 翻译

```json
{"id":7,"op":"translate","index":12,"text":"The quick brown fox."}
```

成功回包：

```json
{"id":7,"index":12,"ok":true,"text":"敏捷的棕色狐狸。"}
```

失败回包（**不影响其他段**）：

```json
{"id":7,"index":12,"ok":false,"error":"HTTP 429: rate limit"}
```

| 字段 | 必填 | 说明 |
|---|---|---|
| `index` | **是** | 你自己定的段落序号，回包原样带回。**必须唯一** |
| `text` | 是 | 待翻文字。空串或纯空白会直接回空串，不花 API |
| `ctx` | 否 | 上文背景，用于理解指代。**会被拼进系统提示词，不会被翻译** |

三条规则：

1. `index` 重复 → 回 `ok:false`，错误含「重复提交」。这是为了防止结果静默覆盖。
2. `index` 缺失 → 回 `ok:false`。
3. 空文本 → 直接回 `ok:true, text:""`，不发请求。

### 3.3 结束

```json
{"id":9,"op":"done"}
```

回包：

```json
{"ok":true,"received":100,"translated":99,"failed":1}
```

收到后桥会等在飞请求全部收尾，再退出。也可以直接关 stdin（EOF），效果相同。

### 3.4 辅助

```json
{"id":2,"op":"ping"}
→ {"id":2,"ok":true,"pong":true,"protocol":1}

{"id":3,"op":"backends"}
→ {"id":3,"ok":true,"backends":[
     {"id":"baidu","label":"百度翻译","ready":true},
     {"id":"custom:某平台","label":"OpenAI·某平台","ready":false}]}
```

`ready:false` 表示该后端没填密钥。**开工前先查一次**，比跑到一半报错友好。

---

## 4. 后端 id

| id | 说明 | 计费 |
|---|---|---|
| `baidu` | 百度翻译 | 按调用 |
| `tencent` | 腾讯云机器翻译 | 按调用 |
| `alicloud` | 阿里云机器翻译 | 按调用 |
| `caiyun` | 彩云小译 | 按调用 |
| `custom:<平台名>` | 用户自建的 OpenAI 兼容平台 | 通常按 token |

具体有哪些 `custom:` 平台，跑一次 `{"op":"backends"}` 就知道。**不要猜名字**。

**密钥不需要你传**。桥自己读应用配置并解密，你只传后端 id。

---

## 5. Python 客户端（直接用）

仓库里有现成的：[`bridge_client.py`](bridge_client.py)。把它拷到你的脚本旁边，或者加进 `sys.path`。

```python
import sys, os
sys.path.insert(0, r"E:\Files\next_translater\tools")
from bridge_client import Bridge, list_backends

EXE = r"E:\Files\next_translater\release\next-translater.exe"

# 0) 开工前自检
ready = [b["id"] for b in list_backends(EXE) if b["ready"]]
print("可用后端:", ready)

# 1) 握手（密钥不用传；客户端内部自动加 --bridge 参数）
with Bridge(EXE, backend="baidu", src="英文", dst="中文") as b:
    print(f"真实并发 {b.info['parallel']}，超时 {b.info['timeout']}s")

    # 2) 发出去就不等（异步流水）
    for i, para in enumerate(my_paragraphs):
        b.submit(i, para)

    # 3) 一次性收齐，按 index 归位
    texts, errors = b.wait_all()

# 4) 拼回文件
for i, para in enumerate(my_paragraphs):
    if i in errors:
        print(f"第 {i} 段失败: {errors[i]}", file=sys.stderr)
        out = para                    # 失败就保留原文
    else:
        out = texts[i]
    write_back(i, out)
```

`Bridge` 的签名：

```python
Bridge(exe, backend, src, dst, parallel=3, retry=2, max_tokens=4096, system="", timeout=300.0)
b.info                  # 握手回包（dict）
b.submit(index, text, ctx="")
b.wait_all()            # -> (dict[index, 译文], dict[index, 错误])
b.close()               # with 语句自动调
list_backends(exe)      # -> [{"id","label","ready"}, ...]
```

`wait_all()` 的 `timeout` 是**整体等待上限**（默认 300 秒），不是单段超时。单段超时在握手时定。

---

## 6. 拆段建议

桥不限制粒度，但质量差别很大：

| 粒度 | 质量 | 调用次数 | 建议 |
|---|---|---|---|
| 整篇 | 最差（超长会被后端截断） | 1 | 不要 |
| **段落** | 与 App 内批量一致 | 中等 | **推荐** |
| 句子 | 略差（丢上下文） | 多 5 倍 | 只在需要精细控制时用 |

**推荐按段落拆。** 如果担心代词指代，把上一段原文通过 `ctx` 带上：

```python
b.submit(i, para, ctx=paragraphs[i-1] if i else "")
```

---

## 7. 常见坑

| 现象 | 原因 | 解决 |
|---|---|---|
| 进程挂住无输出 | 你同时开了两个线程读 stdout | 只能有一个读线程。用 `bridge_client.py` 现成的 |
| 收到 `ok:false` 但不知道哪段 | 没看 `index` | 回包一定带 `index`，按它归位 |
| 某段一直没回包 | 该段请求超时（默认 180s）会回 `ok:false` | 检查网络；可调大 `hello.timeout` |
| 中文乱码 | Windows 控制台 GBK | 走管道，别在 cmd 里跑；Python 侧设 `PYTHONIOENCODING=utf-8` |
| `找不到 OpenAI 平台「xxx」` | 后端名猜错了 | 先跑 `{"op":"backends"}` 查真实 id |
| 额度耗尽（HTTP 402 / 429） | 后端配额用完 | 换后端，或等额度恢复 |
| 结果顺序乱了 | 以为回包按发送顺序 | 回包是乱序的，必须按 `index` 归位 |

---

## 8. 已验证的事实

| 项 | 状态 |
|---|---|
| 段落级收发、按 `index` 归位 | 已验证（5 段百度真实调用） |
| 重复 `index` 被拒绝 | 已验证 |
| 空文本不发 API | 已验证 |
| 计费 API 自动 `parallel=1` | 已验证 |
| 请求总超时兜底 | 已实现（`net.rs` 本身只有连接超时） |
| 背压（在飞上限） | 已实现 |
| SRT 端到端格式不变 | 已验证（见 `srt_demo.py`） |
| **Markdown / JSON / YAML 等** | **未验证**——拆装逻辑要你自己写 |

---

## 9. 相关文件

| 文件 | 作用 |
|---|---|
| `src-tauri/src/bridge.rs` | 桥的源码（主程序内置，`next-translater.exe --bridge`） |
| `tools/bridge_client.py` | Python 客户端 |
| `tools/bridge_stress.py` | 收发检查（默认 5 段真实调用） |
| `tools/srt_demo.py` | SRT 端到端示例，可当拆装模板参考 |
