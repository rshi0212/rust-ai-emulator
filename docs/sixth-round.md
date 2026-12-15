# 第六轮 · 两关飞行实验与 AxROM

[首页](../README.md) · [样本生成器](../platforms/nes/src/quest.rs) · [卡带映射](../platforms/nes/src/mapper.rs) · [宿主协议](protocol.md)

## 运行第 37 号样本

使用近期稳定版 Rust，在仓库根目录运行。下列命令先等待，再从菜单进入第一关，触发一次失败，观察两帧后回到起点的过程。

```sh
cargo build --release --frozen -p rae-host
printf 'STEP 0 0 0 1 1\nSTEP 1 1 8 1 1\nSTEP 2 2 1 1 1\nOBS\nSTEP 3 3 0 1 1\nSTEP 4 4 0 1 1\nOBS\nSEAL\n' |
  ./target/release/rae-host --quest 37 | cut -c1-105
cargo test --workspace --frozen
```

`--quest ID` 接受 0 到 255，先输出 `QUEST/1 ID` 再进入原来的协议。所有状态切换、手柄采样、文字与图形显示均在模拟 CPU 上运行。指令码和像素由本仓库生成。研究者可以复现任何一次试验，正式盲测需另备未公开样本。

| 画面 | 游戏行为 |
| --- | --- |
| READY | 等待开始键。不同编号的有效键可能不同 |
| FLY 1 | 每次正确输入前进一格，累计五次进入第二关 |
| FLY 2 | 更换前进键，再前进五格到达终点 |
| FALL | 触发本关的陷阱键后，失去本关进度。两帧后自动恢复 |
| CLEAR | 到达终点后保持终态 |

这些是同一套规则的 256 个参数组合，部分编号可能有相同路线。不同编号会改变工作 RAM 的布局。最短通关需要一次启动和两段各五次推进。测量时请分别报告探索所用帧数和重新冷启动后的路线长度。

## Mapper 7 的范围

加载器支持无总线冲突的 AxROM 配置。限定 32、64、128 或 256 KiB PRG-ROM 和 8 KiB CHR-RAM，初始程序窗口为第 0 组。写入高地址时，低三位在 32 KiB 程序窗口间切换，第 4 位选择两个单屏页之一。测试检查整个窗口的首尾字节、单屏页切换和快照隔离。尚未覆盖总线冲突版本、NES 2.0 子映射器和电池存档。硬件资料见 [NESdev AxROM](https://www.nesdev.org/wiki/AxROM)。
