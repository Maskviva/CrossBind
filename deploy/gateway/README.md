# CrossBind 多人入口：Linux amd64 + Docker + Wine

适用范围：已有的可信私网离线测试服，BDS 1.26.60（2225）、LeviLamina、Pier ABI 3，Compose 服务名为 `minecraft-creative`。这个包是两个原生 Linux 程序，不放进 `mods/`，也不用 Wine 启动。Rust 转换游戏包，Go 处理两端连接。原服务的 `local transport bridge off` 应保留，不要同时打开 `CROSSBIND_LOCAL_BRIDGE`。

- RakNet 客户端 → 网关的 UDP 入口 → 同一网络空间里的 BDS NetherNet。玩家填原来的 `server-port`。独立会话上限为 `min(max-players, 16)`，缺 `max-players` 按 10；BDS 自身的总人数限制仍然生效。
- 原生 NetherNet 客户端仍直接连接 BDS，同版 2225 不走网关。**不接管异版 NetherNet 登录**。探针可以指定 RakNet，不能由此推断每种原版客户端都提供这种选择。
- 网关不替玩家做 Xbox 身份认证，不转交登录凭据。按来源 IPv4 和小写昵称生成独立的 `CB…` 离线别名与 UUID，同一别名不能重复在线。更换来源或昵称可能得到新存档，原生存档不会自动合并。不要给别名授予管理权限。来源限制不是身份认证，同一 NAT 后的用户可能共用来源，不能防止冒名。仅限可信玩家和隔离网络，切勿在公网发布。网关的来源限制不保护 BDS 自有端口。
- 不支持强制资源包、分屏和在线服。不会修改 `server.properties`，也不会在端口占用时换号。程序只在启动时读取文件；声明的服务端版本是部署方提供的，不能从配置自动核实 BDS 构建号。

## 先核对原服务

1. 确认服务键确实是 `minecraft-creative`（不是 `container_name`）。若不同，修改 `compose.crossbind.yaml` 中的 `network_mode` 和 `depends_on` 两处。不要同时给网关设置 `ports` 或 `networks`。示例针对 Docker Compose 默认桥接网络。
2. 只适用于已经设置 `online-mode=false` 的测试服。缺少该键或值为 `true` 都会拒绝启动，不要为了启用网关关闭线上认证。`transport` 可以缺省或为 `nethernet`。`server-ip` 为空或 `0.0.0.0` 时通过回环连接后端；指定私网 IPv4 必须是容器实际本地地址。`127.0.0.1` 仅供同网络空间回环测试。
3. 玩家入口端口 `server-port` 缺省 19132。原生 NetherNet TCP 信令和网关 RakNet UDP 可以同号，但 NetherNet 还需要单独的 UDP 数据端点。**先检查 `server-udp-ports`**：若它是 `19132`，或其本地/公开范围包含 `server-port`，本包会拒绝启动。可在备份后给隔离服选另一个空闲 UDP 数据端口，例如 `server-udp-ports=19134`，同时调整 Docker 映射、私网防火墙并重启 BDS；玩家仍填 `19132`。已有不冲突的固定数据端口或范围就保留。未设置时可能采用临时端口，不保证可穿过 Docker NAT。
4. 端口发布归原服务。以下示例只展示原服务需要的映射，假定测试宿主的私网 IP 为 `192.168.10.20`，BDS 数据端口选了 19134。请合并到原文件，替换成实际值，保留其他必要端口，避免重复映射或意外发布到所有网卡。

```yaml
services:
  minecraft-creative:
    ports:
      - "192.168.10.20:19132:19132/tcp"
      - "192.168.10.20:19132:19132/udp"
      - "192.168.10.20:19134:19134/udp"
```

## 安装与检查

在原 `compose.yaml` 所在目录执行。以下路径和玩家 IP 只作示例。设置为真实 Linux 宿主文件路径，且保证容器 UID 65532 有读取权限。不要复制密码、世界、整套服务器目录或 Docker 套接字到网关。

```sh
sha256sum -c crossbind-gateway-linux-amd64.tar.gz.sha256
tar -xzf crossbind-gateway-linux-amd64.tar.gz
(cd crossbind-gateway && sha256sum -c SHA256SUMS)
export CROSSBIND_SERVER_PROPERTIES=/srv/minecraft/creative/server.properties
export CROSSBIND_TRUSTED_CIDRS=192.168.10.41/32,192.168.10.42/32
docker compose -f compose.yaml -f crossbind-gateway/compose.crossbind.yaml config --quiet
docker compose -f compose.yaml -f crossbind-gateway/compose.crossbind.yaml up -d --build crossbind-gateway
docker compose -f compose.yaml -f crossbind-gateway/compose.crossbind.yaml logs --tail=40 crossbind-gateway
```

若长期使用，将变量存到当前 Compose 项目自己的 `.env`，不要覆盖现有文件。`CROSSBIND_TRUSTED_CIDRS` 必填，只允许 RFC 1918 私网或回环 IPv4 CIDR，优先为每名测试者填写 `/32`。不要把被宿主代理或 NAT 汇总的地址当作玩家身份，也不要为排障扩大到整个 Docker 网络。若要改解包目录，可设置 `CROSSBIND_GATEWAY_DIR`。

`RakNet UDP port 19132 bound` 只表示网关已成功绑定；实际连入后才会有 `session … spawned … -> 2225 nethernet`。若 `backend login` 超时，先检查 BDS 是否已就绪、`server-ip` 是否能在共用网络空间访问、NetherNet 本身及 LeviLamina 的网络补丁日志。若 `cannot bind`，检查 UDP 冲突。修改文件、原服务 IP 或重建原容器后，用相同两份 Compose 文件重新创建网关，确保挂载的文件与网络空间仍对应当前服务。

只停网关：

```sh
docker compose -f compose.yaml -f crossbind-gateway/compose.crossbind.yaml stop crossbind-gateway
```

本地验收使用 Windows 隔离 BDS + 三个 Go 协议探针；不等于已验证你宿主的 Docker、Wine、NAT 或原版客户端。在副本上核对原生同版和异版连接、玩家存档与插件兼容性后再决定是否使用。
