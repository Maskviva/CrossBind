# 加一个版本

## 工具：先跑一遍 diff

```bash
python3 tools/diff-protocol.py /path/to/ll-1.26.20 /path/to/ll-1.26.30
```

两个参数是两个版本的 LeviLamina 生成头文件目录（就是 `ll.zip` 解出来那种，里面有
`mc/`）。输出三段：

1. **包 id 增删改** —— 来自 `MinecraftPacketIds.h`。重点看有没有 `RENUMBERED`：
   本项目的 handler 表是按 id 索引的共享表，一旦发生重编号，整套假设就不成立了
2. **结构变了的包** —— 逐包列出增/删/改的成员
3. **值有变化的枚举** —— 直接给出 `IdShift::inserted(count, at)` 的写法

**一个必须理解的局限**：头文件里的成员声明顺序是 C++ 类布局，不一定等于线序 ——
线序由 `write()` 决定，而 `write()` 不在头文件里。所以这个脚本可靠地告诉你**什么变了**，
并强烈暗示**变在哪**，但最终的字段顺序还得从 EndstoneMC/protocol-docs 拿（那边是用
Cereal 反射抽的真实序列化顺序）。

正确用法：**用脚本把要看的包缩小到几个，再去 protocol-docs 查这几个包的确切布局。**

## 需要什么

**先要数据，再写代码。** 加一个版本 N 的前提是拿到 N 和相邻版本之间**确切**的线格式
差异。可用的来源：

- EndstoneMC/protocol-docs 对应版本分支的 JSON
- 两个版本 BDS 的 `mc/network/packet/*.h` 头文件 diff
- gophertunnel / CloudburstMC 的 protocol 包，按版本打的 tag

  gophertunnel 的 **git 历史**比 tag 好用：`minecraft/protocol/info.go` 每次版本
  bump 都是一个提交，`git log -p -- minecraft/protocol/info.go` 直接给出协议号对照，
  再 `git diff <bump>^ <bump> -- minecraft/protocol` 就是那一档的线格式 diff 本身。
  v1001 -> v2168 就是这么做出来的。**先查包 id 有没有重编号**
  （`git diff ... -- minecraft/protocol/packet/id.go`），没有再往下做。
  另外注意区分真正的线格式变化和纯重构：1.26.40 把 `SubChunkRequest` 的三个 int32
  换成了 `io.SubChunkPos`，看着像改了，其实 `SubChunkPos` 就是三个小端 int32。

**不要靠推测。** 一个字段猜错，它后面所有字段全部错位，而报错会出现在完全无关的包上 ——
这类 bug 的排查成本远高于"暂时不支持这个版本"。

## 步骤

### 1. 登记版本

`crates/bedrock-protocol/src/versions.rs`：

```rust
Version { protocol: 844, name: "1.21.111" },  // 加进 VERSIONS（降序）
pub const TRANSLATABLE: &[u32] = &[844, 859, ...];  // 确认能翻译之后再加进这里
```

`VERSIONS` 只影响日志措辞，随时能加。`TRANSLATABLE` 是承诺 —— 只有在翻译步骤真的写完
之后才加进去，否则 `steps::tests::every_adjacent_pair_has_both_directions` 会直接失败
（这正是它存在的意义）。

### 2. 写翻译步骤

新建 `crates/bedrock-protocol/src/steps/v844_v859.rs`，照抄 `v860_v898.rs` 的结构：

```rust
pub fn downgrade() -> Translator { Translator::new("v859->v844", 844, 859) /* ... */ }
pub fn upgrade()   -> Translator { Translator::new("v844->v859", 859, 844) /* ... */ }
```

命名约定：`Translator::new(name, server_protocol, client_protocol)`。
`server_protocol` 是这一步在 serverbound 方向**输出**的版本。

然后在 `steps/mod.rs` 的 `all()` 里加上这两个。

### 3. 三类改动怎么写

**枚举 id 插入** —— 用 `IdShift`：

```rust
const SOUND: IdShift = IdShift::inserted(12, 566);  // 在 566 处插入 12 个
```

`insert_at` 用**新版本**的编号。对声音事件来说它同时是旧版本的 `Undefined` 哨兵值，
所以新版本独有的声音会落到哨兵上 —— 这是有意的：放个哨兵最多播错一个音效，原样透传
会指向一个完全无关的音效，更糟且更难查。

**加/删字段** —— 一对互逆的 handler：

```rust
fn add_flag(w: &mut PacketWrapper, _: &mut ConnState) -> Result<()> {
    w.passthrough::<UVarInt64>()?;  // 每个 passthrough 都要注明是哪个字段
    w.write::<Bool>(false);         // 新版本多出来的
    Ok(())
}
fn drop_flag(w: &mut PacketWrapper, _: &mut ConnState) -> Result<()> {
    w.passthrough::<UVarInt64>()?;
    w.read::<Bool>()?;              // 读掉但不写出去
    Ok(())
}
```

没被读到的尾部字节由 `finish()` 原样附加，所以只需要走到你关心的最后一个字段为止。

**编码变化** —— 用 `map`：

```rust
w.map::<NetworkBlockPos, BlockPos>()?;   // 读旧编码，写新编码
```

`map` 要求两个 codec 的 `Value` 类型相同，所以 `map::<IntLe, Str>()` 编译不过。

### 4. 必须写的测试

**往返测试是硬要求**，不是可选项：

```rust
#[test]
fn add_then_drop_is_the_identity() {
    let original = [/* ... */];
    let widened = run(add_flag, &original);
    assert_eq!(run(drop_flag, &widened), original.to_vec());
}
```

原因：这些步骤会被串联。一个 handler 只要不是严格可逆的，误差就会随跳数累积，而症状
会出现在离出错点很远的地方。往返测试是唯一能在写的时候就抓住这类问题的手段。

id 映射还要加一条全域往返：

```rust
for old in 0..1200u32 {
    assert_eq!(SHIFT.down(SHIFT.up(old)), old);
}
```

### 5. 转不了就丢

目标版本压根没有的包，`cancel` 掉：

```rust
step.cancel_all(Direction::Clientbound, &[ids::SOME_NEW_PACKET])
```

丢一个包损失一个功能，硬转一个对面看不懂的包损失整条连接。

## 补现有的缺口

比 v944 ↔ v975 物品栏那类缺口（见 README）更容易入手 —— 版本图已经通了，只是某些包还
没接 handler。需要的是那几个包在两版之间的字段布局，不是新的基础设施：

- `InventoryContent` / `InventorySlot`：物品前面的容器名字段布局
- `CraftingData`：配方项里用的是 `NetworkItemInstanceDescriptor`（没有 net id），
  **不是** `ItemInstance` —— 用错会把整个配方表改坏
- `AvailableCommands`：类型都在 `commands.rs` 里且有测试，缺的是包级 handler
