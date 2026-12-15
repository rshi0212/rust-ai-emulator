# 第九轮 · 批量操作后逐帧回看

[首页](../README.md) · [协议](protocol.md) · [宿主](../crates/host/src/lib.rs) · [独立测试](../tests/external_audio.py)

在普通进程中，先提交一段按键，再用 `EVENTS` 回看中间帧。这样即使两个端点的画面相同，也能看到中途是否出现过变化。

```sh
cargo build -p rae-host --release --frozen
host=./target/release/rae-host
dir=$(mktemp -d)
"$host" --make-rom dock 37 "$dir/dock.nes"
printf 'ROUTE 0 0 40404080202040\nEVENTS\nEVENTS\nSEAL\n' | "$host" --rom "$dir/dock.nes"
```

两次查询应该得到相同的七组数字，最后一行应为 `VERIFIED 7`。每组依次为变化的 RAM 字节数、变化的像素数和当帧非零音频采样数。初次比较以冷启动状态为准。音频数字反映信号活动，无法据此推断音量或游戏事件。

会话层从初态的副本执行全部已提交的按键，逐帧核对工作 RAM，并比对完整末态。宿主在复核期间重新渲染画面，临时收集结果。校验失败会丢弃整份摘要。观察不会改变请求编号、可重试回执或当前游戏。每次调用都需要一次完整重放，限制在 64 帧内的普通局。研究分支仍然独立。

[两份第三方音频诊断程序](eighth-round.md)各运行三局，每局 56 帧。后 16 帧还通过单独的 OBS、VIDEO 与 AUDIO 指令读取。测试直接从这些原始数据计算三个数字，核对每一行，并检查重复读取与封存。此处不对游戏目标、获胜条件或音频硬件精度作判断。
