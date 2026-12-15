# 第二轮 · 画面、CPU 与研究分支

[首页](../README.md) · [逐步协议](first-round.md) · [验证计划](validation.md)

使用稳定版 Rust，在本仓库根目录构建。诊断程序和画面由仓库内的原创测试素材生成，无需下载 ROM。

```sh
cargo build -p rae-host --frozen
cargo test --workspace --frozen
```

## 能运行到什么程度

| 组件 | 实现范围 | 尚未覆盖 |
| --- | --- | --- |
| [CPU](../platforms/nes/src/cpu.rs) | 151 个官方操作码、寻址、栈、状态位、分支和索引跨页开销，BRK、RTI、NMI | 非官方操作码、外部 IRQ 源和精确总线访问顺序 |
| [图形](../platforms/nes/src/ppu.rs) | 背景图块、属性、调色板镜像、水平或垂直名称表映射、基础滚动、8×8 和 8×16 精灵、翻转、遮挡、每行最多 8 个精灵 | 逐点渲染、扫描线特效、精灵零号碰撞与溢出标志、色彩强调 |
| [总线](../platforms/nes/src/bus.rs) | 内部 RAM 镜像、PPU 端口、手柄 1、OAM DMA 和整段等待 | 精确 DMA 竞争、开放总线、APU 和声音 |
| [卡带](../platforms/nes/src/ines.rs) | 与首轮相同的严格 NTSC NROM、CHR-ROM 子集 | 其他映射器、CHR-RAM、非标准文件头和 PAL |

每条指令完成后才结算设备时间。画面从当前边界的图形状态重建，因此本轮适合检查素材和与输入的关联，无法保证与真机每个像素的显示时刻一致。操作码覆盖测试会执行所有 256 个字节并检查合法性。加减法测试穷举 262,144 种输入组合。其他指令并未逐一通过真机对照，不能据此推断商业游戏兼容率。

## 读取一帧画面

普通会话仍使用 `rae-host --demo`，保留原来的握手和逐步控制。自制 NROM 测试程序通过模拟 CPU 向 PPU 写入图块、调色板和精灵。飞船依照手柄输入移动。两次读取同一边界不会让程序前进。

```sh
printf 'STEP 0 0 128 1 1\nVIDEO\nSEAL\n' | ./target/debug/rae-host --demo | cut -c1-64
```

`VIDEO` 在边界 0 返回 `ERR NoFrame`。之后返回一行，依次为 VIDEO、十进制边界、宽 256、高 240、像素串，字段以单个空格分隔。像素从左到右、从上到下排列，共 61,440 个字符。依次使用大写字母、小写字母、数字、加号和斜线表示索引 0 至 63。每字符表示一个像素，不能把整串按标准 Base64 字节流解码。显示器可自选 RGB 映射。上面的命令为便于阅读只展示每行前 64 个字符。

## 保存与分叉

研究进程单独启动，握手为 `RAE/1 RESEARCH RAM 2048`。普通进程禁止 SAVE、FORK 和 RSTEP。研究进程不接受普通 STEP，也不会返回正式比赛使用的 VERIFIED 标记。

```sh
printf 'RSTEP 0 0 0 0 2 2\nSAVE\nRSTEP 0 1 2 128 3 3\nFORK 0\nRSTEP 1 1 2 0 3 3\nSEAL\n' |
  ./target/debug/rae-host --research --demo
```

| 操作 | 可核对的结果 |
| --- | --- |
| RSTEP 0 0 0 0 2 2 | 根分支等待两帧，得到 OK 0 2 |
| SAVE | 保存当前完整机器、输入前缀与重试收据，返回 SAVED 0 2 |
| RSTEP 0 1 2 128 3 3 | 继续向右三帧，抵达边界 5 |
| FORK 0 | 恢复不可变的 0 号槽位，返回 BRANCH 1 2 1，即新分支 1、边界 2、下一动作 1 |
| RSTEP 1 1 2 0 3 3 | 在新分支中等待三帧，抵达相同边界，RAM 与画面可有差异 |
| SEAL | 重新执行当前路径，核对每帧 RAM 与最终完整状态，成功时返回 RESEARCH 1 5 |

RSTEP 比 STEP 多一个前置分支号。旧分支动作返回 ERR StaleBranch。每个进程最多四个内存槽位，每次分叉替换活动路径，未保存的后续进度不会保留。进程退出即失效。不能跨 ROM、跨构建或跨进程恢复。每条路径最多 3,600 帧，分支累计预算需由研究端另行限制。

## 实验边界

[竞技场](https://github.com/rshi0212/retro-ai-arena)的诊断演示只启用普通逐步进程。正式局和研究分支的证据不可互换。当前封存验证逐帧 RAM 和完整终态，不含逐帧视频哈希或签名。

硬件核对资料包括 [6502 指令参考](https://www.nesdev.org/obelisk-6502-guide/reference.html)、[寻址方式](https://www.nesdev.org/wiki/Addressing_modes)、[PPU 端口](https://www.nesdev.org/wiki/PPU_registers)与[帧时序](https://www.nesdev.org/wiki/PPU_frame_timing)。
