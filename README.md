# 自由翻译器（next-translater）

一个运行在 Windows 上的本地翻译工作台（Tauri 2 桌面应用）。可以翻译文件、批量翻译整个文件夹、人工校对译文并做反向翻译核对，支持保留 Markdown 排版、断点续传和翻译报告。

- 应用名称：自由翻译器
- 版本：3.0.0
- 可执行文件：`next-translater.exe`
- 配置文件目录：`%APPDATA%\com.files.next-translater`

## 一、它能做什么

- **翻译后端**：专用翻译 API（百度翻译、腾讯云机器翻译、阿里云机器翻译、彩云小译）+「OpenAI 平台」两大类。硅基流动、DeepSeek、LM Studio 本地等 OpenAI 兼容服务都在「设置 → OpenAI 平台」里自己添加。
- **单文件翻译**：加载或拖入文件，选好后端和源/目标语言即可翻译；勾选「翻译并导出」会按「原文件名-目标语言翻译.原扩展名」存回原目录。
- **批量翻译**：按文件夹、文件清单（.txt）或拖拽加入，自动去重、支持暂停/继续/停止、失败重试，结束后在桌面生成翻译报告。
- **双向编辑与反翻译**：对照原文修改译文；可把译文反向翻回去核对是否忠实，差异片段会高亮，原文不会被覆盖。
- **排版保留**：代码块、表格、标题、列表等 Markdown 结构会保留，并校验段落数是否异常。
- **窗口与剪贴板**：窗口置顶、贴边自动收起、剪贴板文本自动翻译（内容只在内存里，不写日志、不落盘）。
- **安全与隐私**：配置自动保存，API 密钥用 Windows DPAPI 加密存储；同一时间只运行一个实例。

> 应用内「设置 → 帮助」有完整的图文式使用说明（含批量、编辑器、快捷键等细节），本文只做入门指引。

## 二、第一次使用

1. 打开软件，进入 **设置 → 翻译后端**，填入你所选服务的密钥（获取方法见下一节），填完可以点「测试」确认能否连通。
2. 回到「翻译」页，顶部选翻译后端、源语言和目标语言。
3. 点「从文件加载」或直接把文件拖进窗口，点「翻译」即可；需要保存就勾上「翻译并导出」。

## 三、各翻译后端密钥的获取方法

### 3.1 百度翻译（最常用，本文重点）

软件里百度翻译需要两个值：**APPID** 和**密钥**，两种接口模式（`llm` 大模型翻译 / `general` 通用翻译）都要用它们。获取步骤如下：

1. **打开官网**：访问百度翻译开放平台 <https://fanyi-api.baidu.com/>，用百度账号登录；没有账号先注册一个。
2. **完成实名认证**：登录后进入开发者中心，按页面提示完成实名认证（个人填身份证信息，企业用营业执照）。不认证通常无法创建可用的应用或开通服务。
3. **创建应用**：在「我的应用 / 应用列表」里点「创建应用」，按提示填写应用名称、应用描述等信息并提交。
4. **拿到 APPID 和密钥**：应用创建成功后，在应用列表或详情里就能看到 **APPID** 和**密钥（KEY）**。这两个字符串就是软件里要填的内容，复制下来。
5. **开通对应接口**：
   - 想用 `general`（通用翻译 API）：在控制台开通「通用翻译 API」标准版。一般有免费额度，超出后按量计费。
   - 想用 `llm`（大模型翻译 API，本软件默认）：需要在控制台单独申请/开通该服务，按调用计费。没开通就调用会报错。
6. **填进本软件**：打开 **设置 → 翻译后端 → 百度翻译**，粘贴 APPID 和密钥，「接口模式」按你开通的服务选 `llm` 或 `general`，然后点「测试」验证。

> 免费额度、开通入口和页面名称会随官网调整，具体以百度翻译开放平台当前页面为准。密钥相当于你的账号凭证，不要发给别人，也不要写进公开的配置文件。

### 3.2 其他后端（简要）

| 后端 | 需要填写 | 获取入口 |
| --- | --- | --- |
| 腾讯云机器翻译 | SecretId、SecretKey（区域默认 ap-guangzhou） | 腾讯云控制台 → 访问管理 → API 密钥；并在机器翻译 TMT 控制台开通服务 |
| 阿里云机器翻译 | AccessKey ID、AccessKey Secret | 阿里云控制台 → RAM 访问控制 → AccessKey；并开通机器翻译服务 |
| 彩云小译 | Token（API Key） | 彩云小译开放平台申请 |
| OpenAI 平台 | API Key、Base URL、模型名 | 在「设置 → OpenAI 平台」里自建；硅基流动、DeepSeek 等在各自官网申请，LM Studio 本地服务用默认地址即可 |

填好后都可以用各后端卡片上的「测试」按钮检查连通性。

### 3.3 从旧版迁移

「设置 → 帮助」里有「从旧版导入」按钮，会读取旧版「自由翻译器」的配置文件，把后端参数和密钥一起带过来；旧文件只读，不会被改动。

## 四、开发者指南

### 4.1 环境要求

- Node.js + pnpm（本仓库用 pnpm-lock.yaml 锁定依赖；可用 `corepack enable pnpm` 启用）
- Rust 工具链（rustup，Tauri 后端需要；打包脚本在 PATH 找不到 cargo 时会自动补 `%USERPROFILE%\.cargo\bin`）
- 运行打包后的程序需要 WebView2 Runtime（Win11 自带，Win10 需另装 Evergreen 版）
- 脚本需要 PowerShell 7（`pwsh`），不支持 Windows PowerShell 5

### 4.2 启动开发环境

推荐直接双击 `tools/dev.cmd`，或用 PowerShell 7 执行：

```
pwsh -NoProfile -ExecutionPolicy Bypass -File tools\dev.ps1
```

这会跑 `pnpm tauri dev`：Vite 在 1420 端口提供前端，cargo 编译出调试版并打开真实的 Tauri 窗口，前端改动会热更新。

只想调界面时可用 `tools\dev.ps1 -Web`（等价于 `pnpm dev`，纯浏览器模式）。注意这种模式没有 Rust 后端，所有配置读写都会回退到默认值，翻译功能不可用。

### 4.3 打包成 exe

```
pwsh -NoProfile -ExecutionPolicy Bypass -File tools\build.ps1
```

默认做 release 构建（`pnpm tauri build`，内部依次跑 `tsc --noEmit`、`vite build`、`cargo build --release`），成功后把单个 exe 拷到 `release\next-translater.exe` 作为分发位。

```
pwsh -NoProfile -ExecutionPolicy Bypass -File tools\build.ps1 -Snapshot
```

`-Snapshot` 走 debug 档，编译快得多，产物可独立运行，但不会覆盖 `release\` 里的正式版本。

项目配置 `bundle.active = false`，只产内嵌前端的单 exe，不生成安装包。首次 release 编译可能要十几分钟，之后是增量编译。

### 4.4 常用命令

| 命令 | 作用 |
| --- | --- |
| `pnpm install` | 安装前端依赖（首次或清理后） |
| `pnpm dev` | 只启动 Vite 前端（浏览器模式，无后端） |
| `pnpm build` | 类型检查 + 构建前端到 `dist/` |
| `pnpm tauri dev` | 启动完整桌面开发环境 |
| `pnpm tauri build` | 打包桌面应用 |

## 五、项目结构

```
src/                  React 前端（页面、组件、状态、调用后端的封装）
src-tauri/            Rust/Tauri 后端（IPC 命令、配置存储、窗口行为、翻译调用）
tools/                启动与打包脚本（dev.ps1/cmd、build.ps1/cmd 等）
release/              打包后的分发 exe（构建脚本生成）
```
