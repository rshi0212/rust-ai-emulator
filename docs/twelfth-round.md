# 第十二轮 · Tempo

[首页](../README.md) · [卡带逻辑和测试](../platforms/nes/src/field/tempo.rs) · [竞技场实验](https://github.com/rshi0212/retro-ai-arena/blob/main/docs/twelfth-round.md)

## 生成三个公开样本

```sh
cargo build --release --frozen -p rae-host
out=$(mktemp -d)
for id in 37 47 101; do
  target/release/rae-host --make-rom tempo "$id" "$out/tempo-$id.nes"
done
(cd "$out" && sha256sum *.nes)
```

也可以下载成功的 push 工作流生成的 `Rust-AI-Emulator-Tempo`，解压后在同一目录执行 `sha256sum -c SHA256SUMS`。压缩包包含三份原创程序、校验记录和授权文件。

## 怎样算完成

每次垂直消隐后，程序从手柄串行口读八位输入。每一段要连续按住指定单键 2 至 4 帧，全部松开 1 至 3 帧，紧接着按另一个单键。成功点亮一盏灯，失误清除当前计数并保留已亮的灯。点亮三盏灯后出现完成标记，后续输入不再改变进度。

按键、时机和推进逻辑全部写入 NROM 的 PRG。运行时 X 寄存器计时，Y 保存灯数。RAM 中既有按键回显和时钟，也有当前计数和灯数。画面底部的信号灯会自行闪烁。宿主沿用原有逐帧接口，不提供按键提示或额外状态。合法参数为 0 到 255。

37 和 101 的按键对应关系相同，时机和部分 RAM 位置变化。47 更换了按键。三个样本用于区分记住按键、重新测量时长和误用经验。它们共享同一套规则，不能代表跨游戏泛化。其它卡带仍由原来的哈希测试保护。

## 验证

```sh
cargo test --workspace --frozen
```

测试覆盖全部 256 组参数的按键和时长约束。另对五组参数实际运行每一段，检查过早或过晚松开、过早或过晚接键、同时按两键、成功后继续输入。计时单位为模拟帧。在本项目的宿主中验证，尚未对照实体 NES 的通电与显示时序。
