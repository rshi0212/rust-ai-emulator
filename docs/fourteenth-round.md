# 第十四轮 · 从同一快照试按多条路线

[首页](../README.md) · [宿主实现](../crates/host/src/probes.rs) · [协议测试](../crates/host/tests/probes.rs) · [竞技场对照实验](https://github.com/rshi0212/retro-ai-arena/blob/main/docs/fourteenth-round.md)

研究模式已有四个不可变 SAVE 槽。现在同一个进程可以从任一槽位反复试按，试错后自动丢弃分支。无需推进当前游戏，也无需为每个候选重启宿主。正式比赛不开放此接口。

```sh
cargo build --release --frozen -p rae-host
printf 'SAVE\nPROBE 0 0 0 1 808000\nPROBE 0 1 0 1 808001\nOBS\nSEAL\n' |
  target/release/rae-host --research --demo | cut -c1-60
```

第一条路线执行右、右、松开。第二条只改变末帧，响应中复用长度为 2。OBS 仍显示第 0 帧。SEAL 只封存未推进的活动路径，不为任何试按路线计分。

## 研究协议

`PROBE branch id slot reuse hex` 逐帧读取连续 1 至 48 个手柄字节。branch 对应当前分支，id 是从 0 开始、跨 FORK 连续的试按编号，独立于 RSTEP。slot 对应当前进程的 SAVE 槽。reuse 取 0 时每次从该槽重新执行全部输入，不读写缓存。取 1 时可以复用同槽位下按键历史逐字节相同的最长前缀。每次至少执行末帧，即使整条路线与上一次相同。

成功返回 `SAMPLE branch id slot reused end ram`。reused 是省去的输入帧数，end 是槽位边界加上完整路线长度，ram 是 2048 字节的十六进制串。宿主用两份完整机器副本逐帧执行余下输入，每帧比较完整状态。只有全部一致后，才提交倒数第二帧的非空前缀快照和试按收据。失败不占用编号。收到异常响应、超时或连接中断时，客户端应放弃整个批次。

| 限制 | 行为 |
| --- | --- |
| 全进程最多 32 个自动前缀 | 按插入顺序淘汰，未命中时重新执行，原有四个 SAVE 槽不受影响 |
| 每进程最多 4096 次成功试按 | 达到上限返回 ERR Budget，单条终点仍受 3600 帧限制 |
| 过期分支、编号错误、槽位不存在 | 分别返回 ERR StaleBranch、ERR Sequence、ERR Slot |
| 非法输入、执行失败或副本不同 | 分别返回 ERR Route、ERR Fault、ERR Diverged |

快照只驻留内存，不跨进程、ROM 或构建保存。双副本都从同一前缀开始，不能排除缓存本身出错。竞技场用独立冷启动做对照和终点复核。研究结果不能替代正式比赛回放。
