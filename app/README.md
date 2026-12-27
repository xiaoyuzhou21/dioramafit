# dioramafit 桌面 App

给不用命令行的人准备的版本：双击打开，填个种子、选个主题、拖一下大小，
点「生成这座岛」，GLB 模型和预览图就写到你电脑上了。生成全在本机，不联网。

说在前面，免得误会：

- 这是方块拼搭的微缩景观小玩具，**不是 Blender 替代品**，
  生成的模型也**没宣称能拿去 3D 打印**（没有做打印方向的检查和修复）。
- App **没有买代码签名证书**，所以第一次打开系统大概率会拦一下，
  下面写了各平台怎么放行。不想折腾的话，仓库根目录的 CLI 和
  `demo/index.html` 都不用签名。

## 用起来什么样

1. 填种子（或者点「随机来一个」）。同一个种子+主题+大小，永远长出同一座岛。
2. 选主题：港湾夜色 / 森林白天 / 沙漠绿洲 / 雪原小村。
3. 拖大小：7 到 21 格，默认 11。
4. 点生成。默认写到**下载目录下的 `dioramafit` 文件夹**，
   文件名像 `seed-42-harbor-night.glb` / `seed-42-harbor-night.png`；
   也可以点「换个文件夹」自己选位置。
5. 界面里直接看预览图和文件路径，点「打开所在文件夹」就能去拿文件。

注意：同一种子+主题再生成会覆盖旧文件（大小不同也一样），想留着先改个名。

GLB 可以拖进 Blender、Unity、Godot，或者在线 glTF 查看器里转着看。

## 第一次打开被系统拦了怎么办（未签名）

- **macOS**：在 Finder 里右键（或按住 Control 点）App 图标 →「打开」→
  再点一次「打开」。还不行的话，终端里跑
  `xattr -dr com.apple.quarantine /Applications/dioramafit.app`
  （路径按你放的位置改）。这是 ad-hoc 签名、没公证的正常表现。
- **Windows**：SmartScreen 弹窗点「更多信息」→「仍要运行」。
  老系统如果缺 WebView2 运行时，安装程序会引导下载（微软官方组件）。
- **Linux**：AppImage 先 `chmod +x` 再双击/运行；
  deb 用包管理器装，会拉 webkit2gtk 等系统依赖。

## 体积，先说实话

CLI 本体只有四百多 KB（零依赖、单文件）。桌面 App 不可能还是这个数：
Tauri 用系统自带的 WebView（macOS 的 WKWebView、Windows 的 WebView2、
Linux 的 WebKitGTK），不像 Electron 那样把整个浏览器塞进来，
但壳子 + 打包的 CLI sidecar + 图标，安装包通常还是会到几 MB 到十几 MB 量级。
具体数字以 CI 产出的 artifact 为准，这里不先吹一个没测过的数。
Linux 上 WebKitGTK 是系统依赖，deb 会声明、AppImage 会打包一部分，
所以 Linux 包的体积和依赖情况跟另外两个平台不太一样。

## 自己构建

前置：Rust（rustup）、Node 20+，Linux 还要装 webkit/gtk 开发库
（命令见 `ci-app.yml` 里那一步）。三平台的官方前置清单：
<https://v2.tauri.app/start/prerequisites/>

工具链有个坑先说清：仓库根目录 `rust-toolchain.toml` 把 CLI 钉在 1.85.0，
但 Tauri 2 的依赖树已经要求更新的 rustc（锁文件里有 crate 要求 1.87）。
所以 **CLI 用钉版、App 用 stable**，构建 App 时要带 `RUSTUP_TOOLCHAIN=stable`。

```bash
# 1. 先构建 CLI，并复制成 Tauri 认识的 sidecar 命名
#    <triple> 换成你的平台，如 aarch64-apple-darwin /
#    x86_64-pc-windows-msvc（带 .exe）/ x86_64-unknown-linux-gnu
cargo build --release
mkdir -p app/src-tauri/binaries
cp target/release/dioramafit app/src-tauri/binaries/dioramafit-<triple>

# 2. 装 Tauri CLI（前端是纯 HTML/CSS/JS，没有构建步骤，
#    package.json 只是用来拿这个打包工具）
cd app && npm ci

# 3. 开发运行 / 打包
RUSTUP_TOOLCHAIN=stable npx tauri dev
RUSTUP_TOOLCHAIN=stable npx tauri build
```

开发时如果 sidecar 没放对位置，App 会回退去找仓库根目录的
`target/release/dioramafit`；也可以用环境变量 `DIORAMAFIT_CLI=/path/to/dioramafit`
指一个现成的 CLI。打包版则用随包的 sidecar（和 App 可执行文件同目录）。

CI 在 `ci-app.yml`（集成时移到 `.github/workflows/`）：手动触发，
macOS arm64 / macOS x86_64（交叉编译）/ Windows x64 / Linux x64 四个目标，
产物是 Actions artifacts，不是 Release，也没有签名。

## 目录里都有啥

```
app/
  src/                 前端，纯 HTML/CSS/JS，无构建工具
  src-tauri/
    src/lib.rs         generate / open_folder / default_output_dir 三个 command
    tauri.conf.json    产品名、identifier、打包目标、sidecar、asset 协议
    capabilities/      前端最小权限（核心 API + 选文件夹对话框）
    icons/             由 docs/harbor-night-seed42.png 裁切生成的图标
    binaries/          sidecar 占位目录，二进制不进仓库
  ci-app.yml           三平台 CI（待移入 .github/workflows/）
  package.json         只声明 Tauri CLI 这个 devDependency
```

一个取舍说明：预览图通过 Tauri 的 asset 协议显示，静态 scope 只开了
`$DOWNLOAD/dioramafit/**`，没有把整个磁盘暴露给 webview；
用户自己选了别的输出文件夹时，Rust 侧在生成时只给那一个目录运行时授权。
