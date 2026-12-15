# 第五轮 · 延迟操作与 DMC

[首页](../README.md) · [ECHO 样本](../platforms/nes/src/echo.rs) · [DMC](../platforms/nes/src/apu/dmc.rs) · [采样时钟](../platforms/nes/src/apu.rs) · [宿主协议](protocol.md)

## 复现一次延迟输入

运行下列命令只需稳定版 Rust。先按一帧向上，再松开两帧。这里截短了音频行以便在终端阅读。

```sh
cargo build -p rae-host --frozen
printf 'STEP 0 0 16 1 1\nOBS\nSTEP 1 1 0 1 1\nOBS\nSTEP 2 2 0 1 1\nOBS\nAUDIO\nSEAL\n' |
  ./target/debug/rae-host --echo 37 | cut -c1-305
cargo test --workspace --frozen
```

`--echo ID` 接受 0 到 255。首行返回 `ECHO/1 ID`，随后沿用原有握手。与 [LAB/1](fourth-round.md) 相比，6502 程序把读到的手柄位暂存一到三帧，再消费最旧的输入。37 号样本中，第 1 帧的操作在第 3 帧才使飞船前进。手柄副本会先出现又消失，自动计数器持续更新。区分这些变化是此组样本的测试目标。旧的 LAB、CHALLENGE、演示和本地 ROM 入口均保留。

ECHO 沿用 LAB 的图形和目标规则。测试中的 256 个编号是同一程序的变体，不能据此推断其他游戏的兼容性。程序还通过寄存器启动 17 字节的原创采样，音高变化的脉冲声与采样一起进入 48 kHz 单声道输出。

## 第五个声音通道

| 实现 | 可复核的行为 |
| --- | --- |
| 寄存器与输出 | 16 种 NTSC 速率，7 位直接输出，低位优先的差分解码，音量计数器有界 |
| 读样本 | 通过当前卡带映射取字节，支持地址回绕和循环。读缓冲与输出移位单独保存 |
| 中断 | 读完最后一个字节即可置位。读取状态保留 DMC 中断，写使能寄存器或关闭采样中断可清除 |
| 时钟 | 取样等待同时推进 CPU 时间、PPU 和音频。分块执行和复制实例均能重现采样流 |

当前在指令边界处理访存，每次取样固定计入 4 个周期。尚未实现精确的总线相位、OAM 与 DMC 争用、重复读副作用或模拟滤波。混音沿用线性整数近似，直接电平可留下直流分量。原始音轨用于一致性测试。

参考硬件说明见 NESdev 的 [DMC](https://www.nesdev.org/wiki/DMC)、[DMA](https://www.nesdev.org/wiki/DMA) 与 [APU 寄存器](https://www.nesdev.org/wiki/APU_registers)。代码为本项目的 Rust 实现。
