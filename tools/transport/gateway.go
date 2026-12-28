package main

import (
	"errors"
	"fmt"
	"net"
	"net/netip"
	"os"
	"strconv"
	"strings"
	"sync"

	"github.com/google/uuid"
	"github.com/sandertv/go-raknet"
	"github.com/sandertv/gophertunnel/minecraft"
	"github.com/sandertv/gophertunnel/minecraft/protocol/login"
)

type trusted []netip.Prefix

func sources(raw string) (trusted, error) {
	var result trusted
	for _, value := range strings.Split(raw, ",") {
		prefix, err := netip.ParsePrefix(strings.TrimSpace(value))
		ok := false
		if err == nil && prefix == prefix.Masked() {
			for _, network := range []string{"127.0.0.0/8", "10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"} {
				block := netip.MustParsePrefix(network)
				if block.Contains(prefix.Addr()) && block.Bits() <= prefix.Bits() {
					ok = true
					break
				}
			}
		}
		if !ok || len(result) >= 64 {
			return nil, errors.New("CROSSBIND_TRUSTED_CIDRS must list 1-64 explicit private or loopback IPv4 networks")
		}
		result = append(result, prefix)
	}
	return result, nil
}

func (t trusted) accepts(addr net.Addr) bool {
	udp, ok := addr.(*net.UDPAddr)
	if !ok || udp == nil {
		return false
	}
	ip := udp.AddrPort().Addr().Unmap()
	for _, p := range t {
		if p.Contains(ip) {
			return true
		}
	}
	return false
}

type privateConn struct {
	net.PacketConn
	trusted
}

func (c privateConn) ReadFrom(buf []byte) (int, net.Addr, error) {
	for {
		n, addr, err := c.PacketConn.ReadFrom(buf)
		if err != nil || c.accepts(addr) {
			return n, addr, err
		}
	}
}

func (t trusted) ListenPacket(_, address string) (net.PacketConn, error) {
	c, err := net.ListenPacket("udp4", address)
	if err != nil {
		return nil, err
	}
	return privateConn{c, t}, nil
}

type privateRakNet struct {
	minecraft.RakNet
	sources trusted
}

func (r privateRakNet) Listen(addr string) (minecraft.NetworkListener, error) {
	return raknet.ListenConfig{UpstreamPacketListener: r.sources}.Listen(addr)
}

func offlinePlayer(addr net.Addr, name string) login.IdentityData {
	ip := addr.(*net.UDPAddr).AddrPort().Addr().Unmap()
	key := "crossbind/offline/" + ip.String() + "/" + strings.ToLower(name)
	id := uuid.NewSHA1(uuid.NameSpaceURL, []byte(key))
	return login.IdentityData{Identity: id.String(), DisplayName: fmt.Sprintf("CB%x", id[:7])}
}

func endpoints(ip, port string, allow trusted) (string, string, error) {
	backend, err := local(port)
	bind, parseErr := netip.ParseAddr(ip)
	if err != nil || parseErr != nil || !bind.Is4() {
		return "", "", errors.New("invalid IPv4 endpoint")
	}
	if !bind.IsUnspecified() {
		localIP, err := localFilter()
		if err != nil || (!bind.IsPrivate() && !bind.IsLoopback()) || !localIP(net.ParseIP(ip)) {
			return "", "", errors.New("server-ip must be a local private IPv4 address")
		}
		backend = net.JoinHostPort(ip, port)
	}
	hasRemote := false
	for _, p := range allow {
		if !p.Addr().IsLoopback() {
			hasRemote = true
		}
	}
	if !hasRemote && bind.IsUnspecified() {
		ip = "127.0.0.1"
	}
	if bind.IsLoopback() && hasRemote {
		return "", "", errors.New("server-ip is loopback-only but trusted network is remote")
	}
	return net.JoinHostPort(ip, port), backend, nil
}

func gateway(args []string) error {
	allow, err := sources(os.Getenv("CROSSBIND_TRUSTED_CIDRS"))
	if err != nil {
		return err
	}
	front, back, err := endpoints(args[0], args[1], allow)
	if err != nil {
		return err
	}
	max, err := strconv.Atoi(args[2])
	if err != nil || max < 1 || max > 16 {
		return errors.New("invalid session limit")
	}
	cfg, err := config(args[3], max)
	if err != nil {
		return err
	}
	protocols := make(map[int32]bool)
	for _, p := range cfg.AcceptedProtocols {
		protocols[p.ID()] = true
	}
	cfg.Allow = func(a net.Addr, _ login.IdentityData, _ login.ClientData) (string, bool) {
		return "Private gateway", allow.accepts(a)
	}
	listener, err := cfg.ListenNetwork(privateRakNet{sources: allow}, front)
	if err != nil {
		return fmt.Errorf("cannot bind RakNet UDP %s; check server-udp-ports and existing listeners: %w", front, err)
	}
	defer listener.Close()
	if err := writeFull(os.Stdout, []byte("CBT2")); err != nil {
		return err
	}
	shared := parentLink()
	slots := make(chan uint32, max)
	for i := range max {
		slots <- uint32(i + 1)
	}
	var players sync.Map
	for {
		c, err := listener.Accept()
		if err != nil {
			return stageError("gateway accept", err)
		}
		conn := c.(*minecraft.Conn)
		if !allow.accepts(conn.RemoteAddr()) || !protocols[conn.Proto().ID()] {
			conn.Close()
			continue
		}
		player := offlinePlayer(conn.RemoteAddr(), conn.IdentityData().DisplayName)
		if _, exists := players.LoadOrStore(player.DisplayName, true); exists {
			listener.Disconnect(conn, "Offline player already connected")
			continue
		}
		select {
		case key := <-slots:
			go func() {
				tr := &pipe{link: shared, key: key}
				if err := session(conn, back, tr, player); err != nil {
					fmt.Fprintln(os.Stderr, "[crossbind-gateway] session", key, "failed:", err)
				}
				players.Delete(player.DisplayName)
				fmt.Fprintln(os.Stderr, "[crossbind-gateway] session", key, "closed")
				slots <- key
			}()
		default:
			players.Delete(player.DisplayName)
			listener.Disconnect(conn, "Gateway full")
		}
	}
}
