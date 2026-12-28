package main

import (
	"bytes"
	"context"
	"encoding/binary"
	"errors"
	"fmt"
	"io"
	"net"
	"os"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/df-mc/go-nethernet"
	"github.com/pion/webrtc/v5"
	"github.com/sandertv/gophertunnel/minecraft"
	"github.com/sandertv/gophertunnel/minecraft/protocol/login"
	"github.com/sandertv/gophertunnel/minecraft/protocol/packet"
)

func localFilter() (func(net.IP) bool, error) {
	ips := map[string]bool{}
	addrs, err := net.InterfaceAddrs()
	if err != nil {
		return nil, err
	}
	for _, a := range addrs {
		if ip, ok := a.(*net.IPNet); ok && ip.IP.IsGlobalUnicast() {
			ips[ip.IP.String()] = true
		}
	}
	return func(ip net.IP) bool { return ip.IsLoopback() || ips[ip.String()] }, nil
}

func localNetherNet() (minecraft.NetherNet, error) {
	allowed, err := localFilter()
	if err != nil {
		return minecraft.NetherNet{}, err
	}
	settings := nethernet.NewSettingEngine()
	settings.SetIncludeLoopbackCandidate(true)
	settings.SetIPFilter(func(i webrtc.IPFilterInfo) bool { return allowed(i.IP) })
	settings.SetRemoteIPFilter(allowed)
	api := webrtc.NewAPI(webrtc.WithSettingEngine(settings))
	return minecraft.NetherNet{Dialer: nethernet.Dialer{API: api}}, nil
}

func local(port string) (string, error) {
	p, err := strconv.ParseUint(port, 10, 16)
	if err != nil || p == 0 {
		return "", errors.New("invalid port")
	}
	return fmt.Sprintf("127.0.0.1:%d", p), nil
}

func config(versions string, max int) (minecraft.ListenConfig, error) {
	l := minecraft.ListenConfig{MaximumPlayers: max, LoginTimeout: 15 * time.Second, AuthenticationDisabled: true, DisableEducationPacks: true}
	for _, version := range strings.Split(versions, ",") {
		id, err := strconv.ParseInt(version, 10, 32)
		if err != nil || id <= 0 {
			return l, errors.New("invalid protocol list")
		}
		l.AcceptedProtocols = append(l.AcceptedProtocols, wire{minecraft.DefaultProtocol, int32(id)})
	}
	return l, nil
}

func listen(backend, addr, versions string) (*minecraft.Listener, error) {
	if backend != "nethernet" {
		return nil, errors.New("bridge requires a NetherNet backend")
	}
	l, err := config(versions, 1)
	if err != nil {
		return nil, err
	}
	return l.Listen("raknet", addr)
}

type bootstrap struct {
	sync.Mutex
	frames                        [][]byte
	radius, spawn                 []byte
	done                          bool
	haveStart, haveItems, invalid bool
	total                         int
}

func (b *bootstrap) capture(h packet.Header, body []byte, _, _ net.Addr) {
	switch h.PacketID {
	case packet.IDDimensionData, packet.IDVoxelShapes, packet.IDStartGame, packet.IDItemRegistry, packet.IDChunkRadiusUpdated:
	case packet.IDPlayStatus:
		if len(body) != 4 || int32(binary.BigEndian.Uint32(body)) != packet.PlayStatusPlayerSpawn {
			return
		}
	default:
		return
	}
	b.Lock()
	defer b.Unlock()
	if b.done || b.invalid {
		return
	}
	b.total += len(body) + 5
	if b.total > limit || h.SenderSubClient != 0 || h.TargetSubClient != 0 {
		b.invalid = true
		return
	}
	switch h.PacketID {
	case packet.IDStartGame:
		b.invalid, b.haveStart = b.haveStart, true
	case packet.IDItemRegistry:
		b.invalid, b.haveItems = b.haveItems, true
	}
	buf := bytes.NewBuffer(nil)
	if err := h.Write(buf); err != nil {
		return
	}
	buf.Write(body)
	switch h.PacketID {
	case packet.IDChunkRadiusUpdated:
		b.radius = buf.Bytes()
	case packet.IDPlayStatus:
		b.spawn = buf.Bytes()
	default:
		b.frames = append(b.frames, buf.Bytes())
	}
}

func (b *bootstrap) connect(ctx context.Context, addr string, identity login.IdentityData) (*minecraft.Conn, error) {
	d := minecraft.Dialer{Protocol: wire{minecraft.DefaultProtocol, 2225}, IdentityData: identity, ClientData: login.ClientData{GameVersion: "1.26.60"}, DisablePortFollowing: true, DisconnectOnInvalidPackets: true, PacketFunc: b.capture}
	nn, err := localNetherNet()
	if err != nil {
		return nil, err
	}
	return d.DialContextNetwork(ctx, nn, "http://"+addr)
}

func (b *bootstrap) start(front *minecraft.Conn, tr *pipe) error {
	b.Lock()
	b.done = true
	b.Unlock()
	if b.invalid || !b.haveStart || !b.haveItems || b.spawn == nil || b.radius == nil {
		return errors.New("incomplete BDS spawn")
	}
	for _, frame := range b.frames {
		if err := tr.forward(front, false, frame); err != nil {
			return err
		}
	}
	if err := front.Flush(); err != nil {
		return err
	}
	if err := front.SetReadDeadline(time.Now().Add(15 * time.Second)); err != nil {
		return err
	}
	defer front.SetReadDeadline(time.Time{})
	radius := false
	for {
		raw, err := front.ReadBytes()
		if err != nil {
			return err
		}
		id, n := binary.Uvarint(raw)
		if n <= 0 {
			return errors.New("invalid spawn header")
		}
		switch id {
		case packet.IDRequestChunkRadius:
			if radius {
				return errors.New("duplicate initial radius")
			}
			radius = true
			for _, frame := range [][]byte{b.radius, b.spawn} {
				if err := tr.forward(front, false, frame); err != nil {
					return err
				}
			}
			if err := front.Flush(); err != nil {
				return err
			}
		case packet.IDSetLocalPlayerAsInitialised:
			runtimeID, size := binary.Uvarint(raw[n:])
			if !radius || size <= 0 || n+size != len(raw) || runtimeID != tr.runtimeID {
				return errors.New("invalid player initialization")
			}
			return nil
		case packet.IDClientCacheStatus:
		default:
			if err := tr.forward(tr.backend, true, raw); err != nil {
				return err
			}
		}
	}
}

func session(front *minecraft.Conn, addr string, tr *pipe, identity login.IdentityData) error {
	defer front.Close()
	protocolID := front.Proto().ID()
	if _, err := tr.call(2, uint16(protocolID), nil); err != nil {
		return stageError("translation pipe", err)
	}
	defer func() { _, _ = tr.call(3, 0, nil) }()
	ctx, cancel := context.WithTimeout(front.Context(), 30*time.Second)
	defer cancel()
	b := new(bootstrap)
	back, err := b.connect(ctx, addr, identity)
	if err != nil {
		return stageError("backend login", err)
	}
	defer back.Close()
	if len(back.ResourcePacks()) != 0 {
		return errors.New("backend resource packs unsupported")
	}
	if err := back.DoSpawnContext(ctx); err != nil {
		return stageError("backend spawn", err)
	}
	tr.backend = back
	tr.runtimeID = back.GameData().EntityRuntimeID
	if err := b.start(front, tr); err != nil {
		return stageError("frontend spawn", err)
	}
	if tr.key == 0 {
		fmt.Fprintln(os.Stderr, "CrossBind bridge spawned", protocolID, "-> 2225 nethernet")
	} else {
		fmt.Fprintln(os.Stderr, "[crossbind-gateway] session", tr.key, "spawned", protocolID, "-> 2225 nethernet")
	}
	finished := make(chan error, 2)
	run := func(src, dst *minecraft.Conn, up bool) {
		for {
			raw, err := src.ReadBytes()
			if err == nil {
				err = tr.forward(dst, up, raw)
			}
			if err != nil {
				finished <- err
				return
			}
		}
	}
	go run(front, back, true)
	go run(back, front, false)
	err = <-finished
	front.Close()
	back.Close()
	<-finished
	if relayClosed(err) {
		return nil
	}
	return stageError("relay", err)
}

func relayClosed(err error) bool {
	if err == nil {
		return false
	}
	if group, ok := err.(interface{ Unwrap() []error }); ok {
		causes := group.Unwrap()
		for _, cause := range causes {
			if !relayClosed(cause) {
				return false
			}
		}
		return len(causes) > 0
	}
	if cause := errors.Unwrap(err); cause != nil {
		return relayClosed(cause)
	}
	switch err.Error() {
	case "nethernet: SCTP transport closed",
		"nethernet: DTLS transport entered unrecoverable state: closed",
		"nethernet: ICE transport entered unrecoverable state: closed",
		`nethernet: data channel "ReliableDataChannel" closed by remote peer`,
		`nethernet: data channel "UnreliableDataChannel" closed by remote peer`:
		return true
	}
	return errors.Is(err, net.ErrClosed) || errors.Is(err, context.Canceled) || errors.Is(err, io.EOF)
}

func stageError(stage string, err error) error {
	reason := "connection or protocol error"
	if errors.Is(err, context.DeadlineExceeded) {
		reason = "timeout"
	}
	if errors.Is(err, net.ErrClosed) || errors.Is(err, io.EOF) {
		reason = "closed"
	}
	return fmt.Errorf("%s: %s", stage, reason)
}

func parentLink() *link {
	input, output := io.Pipe()
	go func() { _, _ = io.Copy(output, os.Stdin); os.Exit(0) }()
	return &link{reader: input, writer: os.Stdout, failed: func() {
		fmt.Fprintln(os.Stderr, "CrossBind: translation pipe lost; stopping transport")
		os.Exit(1)
	}}
}

func main() {
	if len(os.Args) == 6 && os.Args[1] == "gateway" {
		if err := gateway(os.Args[2:]); err != nil {
			fmt.Fprintln(os.Stderr, "[crossbind-gateway]", err)
			os.Exit(1)
		}
		return
	}
	if len(os.Args) != 4 {
		os.Exit(2)
	}
	network := os.Args[1]
	addr, err := local(os.Args[2])
	if err != nil {
		os.Exit(2)
	}
	l, err := listen(network, addr, os.Args[3])
	if err != nil {
		fmt.Fprintln(os.Stderr, stageError("frontend listen", err))
		os.Exit(1)
	}
	defer l.Close()
	if _, err = os.Stdout.Write([]byte("CBT1")); err != nil {
		return
	}
	shared := parentLink()
	for {
		c, err := l.Accept()
		if err != nil {
			return
		}
		tr := &pipe{link: shared}
		err = session(c.(*minecraft.Conn), addr, tr, login.IdentityData{DisplayName: "CBLab"})
		if err != nil {
			fmt.Fprintln(os.Stderr, "CrossBind bridge:", err)
		}
	}
}
