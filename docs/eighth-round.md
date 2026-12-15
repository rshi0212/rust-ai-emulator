# 第八轮 · 减少进程往返并检验外部 ROM

[首页](../README.md) · [会话](../crates/session/src/lib.rs) · [宿主](../crates/host/src/lib.rs) · [协议](protocol.md) · [外部测试](../tests/external_audio.py)

## 一次提交一段操作

```sh
cargo build -p rae-host --release --frozen
host=./target/release/rae-host
dir=$(mktemp -d)
"$host" --make-rom dock 37 "$dir/dock.nes"
printf 'ROUTE 0 0 40404080202040\nSEAL\n' | "$host" --rom "$dir/dock.nes"
```

输出包括 `ROUTED 0 7` 与 `VERIFIED 7`。一次命令减少标准输入输出往返。控制器不必在相邻动作之间等待模型响应。每个字节仍通过普通帧推进和输入验证，游戏时钟不会跳过中间帧。批次使用临时会话，任意一步失败就放弃整批。请求编号比对与分支限制见协议。此命令不承诺固定的现实帧率。

## 外部程序实测

持续集成在独立目录检出 [xram64/nes-tests 的固定提交](https://github.com/xram64/nes-tests/tree/c871f6fe06b5f00b305e977c50f0d16e1bd444dd)。只把两个通过 SHA-256 检查的文件作为模拟器输入，不运行该仓库的主机脚本。文件与许可保留在原项目，本仓库不分发其二进制文件。

```sh
git clone https://github.com/xram64/nes-tests.git target/independent
git -C target/independent checkout --detach c871f6fe06b5f00b305e977c50f0d16e1bd444dd
python3 tests/external_audio.py target/independent
```

两个程序分别运行一局空输入和两局相同控制。每局先等待 40 帧，在后续 16 帧依次试按右、上、下，中间松开。只读采集工作 RAM、调色板像素与 48 kHz PCM。右键选音后画面发生变化，上键后出现音频，按下方向下键后恢复静音。独立重复的两局观测逐字节一致。

| 程序 | RAM 差异帧数 | 画面差异帧数 | 音频差异帧数 |
| --- | ---: | ---: | ---: |
| SquarePlayer | 16 | 15 | 9 |
| NoisePlayer | 16 | 15 | 11 |

表中差异指相对于空输入对照的变化。这两份交互式音频诊断程序验证响应和确定性。音色的硬件精度、商业游戏兼容率和实体机表现都未由此验证。
