# 第七轮 · 两种可导出的 NES 样本与精灵 0 碰撞

[首页](../README.md) · [ROM 生成器](../platforms/nes/src/field.rs) · [图形](../platforms/nes/src/field/art.rs) · [PPU](../platforms/nes/src/ppu.rs)

## 生成本地文件

使用近期稳定版 Rust，在项目根目录执行。示例使用独立的新目录，宿主拒绝覆盖已有文件。

```sh
cargo build --release --frozen -p rae-host
host=./target/release/rae-host
out=$(mktemp -d)
"$host" --make-rom dock 37 "$out/a.nes"
"$host" --make-rom pulse 37 "$out/b.nes"
sha256sum "$out"/*.nes
printf 'STEP 0 0 0 1 1\nSTEP 1 1 64 1 1\nSEAL\n' | "$host" --rom "$out/a.nes"
cargo test --workspace --frozen
```

每个文件包含 16 字节 iNES 头、16 KiB PRG 和 8 KiB CHR。代码、像素和输入逻辑由项目原创生成。编号取 0 至 255，不同编号可能复用同一布局和路线。生成完毕后只用普通的 `--rom` 入口加载。模拟器不会根据文件名、指令内容或样本类型代替游戏执行移动。

## 为什么要用两种观察

| 游戏 | 任务 | 可观察信息 |
| --- | --- | --- |
| Dock | 在栈桥上取钥匙，回到岔路口后再走向出口 | 位置保存在 CPU 寄存器中，可从画面区分。持钥匙状态写入工作 RAM，拾取前后同一位置的画面可以完全相同 |
| Pulse | 找到能同时点亮三盏灯的开关组合 | 三个开关会改变重叠的灯组。灯的状态同时体现在工作 RAM 和画面中 |

方向和按键布局可随编号改变。两个游戏都包含自动计时和闪烁像素，完成后右上角出现亮色方块，此时操作不再改变任务状态。图形由游戏程序写入 PPU，手柄经 4016 端口轮询，组合按键只处理串行读到的第一个按键。用竞技场复现时，策略只能看到选定的观察，测试脚本在赛后检查终点标记。此处的规则是公开的，样本不属于独立盲测集。未在实体主机上进行验证。

## 精灵 0 命中

新增 PPUSTATUS 第 6 位。逐条指令检查本段 PPU 时间经过的精灵 0 像素与背景非透明像素，覆盖 8×8、8×16、翻转、左侧裁剪、最右列排除、跨行 DMA、读取状态后保留和预渲染行清除。使用现有寄存器和滚动近似，尚未模拟逐点取数流水线、精确的扫描线中途寄存器变化和精灵溢出。参考 [NESdev PPU registers](https://www.nesdev.org/wiki/PPU_registers)。
