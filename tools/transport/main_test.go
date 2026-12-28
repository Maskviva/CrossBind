package main

import (
	"bytes"
	"context"
	"encoding/binary"
	"errors"
	"io"
	"net"
	"strings"
	"testing"

	"github.com/sandertv/gophertunnel/minecraft"
	"github.com/sandertv/gophertunnel/minecraft/protocol"
	"github.com/sandertv/gophertunnel/minecraft/protocol/packet"
)

func TestLoopbackOnly(t *testing.T) {
	if addr, err := local("32225"); err != nil || addr != "127.0.0.1:32225" {
		t.Fatal("non-local address", addr, err)
	}
	for _, port := range []string{"0", "-1", "", "65536", "0.0.0.0:32225", "http://localhost"} {
		if _, err := local(port); err == nil {
			t.Fatal("accepted invalid port", port)
		}
	}
	accept, err := localFilter()
	if err != nil {
		t.Fatal(err)
	}
	for _, addr := range []string{"127.0.0.1", "::1", "127.0.0.2", "::", "0.0.0.0", "invalid"} {
		ip := net.ParseIP(addr)
		if accept(ip) != ip.IsLoopback() {
			t.Fatal("unexpected local ICE candidate policy", addr)
		}
	}
	for _, backend := range []string{"invalid", "raknet", ""} {
		if _, err = listen(backend, "127.0.0.1:0", "2225"); err == nil {
			t.Fatal("accepted non-NetherNet backend", backend)
		}
	}
}

func sharedSockets(t *testing.T) (net.Listener, net.PacketConn) {
	t.Helper()
	var lastErr error
	for range 16 {
		tcp, err := net.Listen("tcp4", "127.0.0.1:0")
		if err != nil {
			t.Fatal(err)
		}
		udp, err := net.ListenPacket("udp4", tcp.Addr().String())
		if err == nil {
			return tcp, udp
		}
		tcp.Close()
		lastErr = err
	}
	t.Fatalf("cannot reserve a loopback port for both TCP and UDP: %v", lastErr)
	return nil, nil
}

func TestSharedServerPort(t *testing.T) {
	tcp, udp := sharedSockets(t)
	defer tcp.Close()
	addr := tcp.Addr().String()
	udp.Close()
	l, err := listen("nethernet", addr, "2193,2225,2259")
	if err != nil {
		t.Fatal(err)
	}
	defer l.Close()
	if other, err := listen("nethernet", addr, "2225"); err == nil {
		other.Close()
		t.Fatal("occupied UDP endpoint was reused or silently replaced")
	}
}

func TestNetworkSettings(t *testing.T) {
	for _, id := range []int32{2168, 2169, 2193, 2225, 2259} {
		p := wire{minecraft.DefaultProtocol, id}
		settings := &packet.NetworkSettings{CompressionThreshold: 256, CompressionAlgorithm: 1, ClientThrottle: true, ClientThrottleThreshold: 42, ClientThrottleScalar: 1, SCTPRecoveryProfile: 2}
		converted := p.ConvertFromLatest(settings, nil)
		buf := new(bytes.Buffer)
		converted[0].Marshal(protocol.NewWriter(buf, 0))
		expected := []byte{0, 1, 1, 0, 1, 42, 0, 0, 128, 63}
		if id == 2259 {
			expected = append(expected, 2)
		}
		if !bytes.Equal(buf.Bytes(), expected) {
			t.Fatal(id, buf.Bytes())
		}
		in := p.Packets(false)[packet.IDNetworkSettings]()
		in.Marshal(protocol.NewReader(buf, 0, true))
		got := p.ConvertToLatest(in, nil)[0].(*packet.NetworkSettings)
		if id < 2259 {
			settings.SCTPRecoveryProfile = 0
		}
		if *got != *settings || buf.Len() != 0 {
			t.Fatal(id, got)
		}
	}
}

func TestStartGameIDsAndBootstrap(t *testing.T) {
	p := wire{minecraft.DefaultProtocol, 2225}
	buf := new(bytes.Buffer)
	w := protocol.NewWriter(buf, 0)
	uid, rid := int64(-300), uint64(512)
	w.ActorUniqueID(&uid)
	w.ActorRuntimeID(&rid)
	buf.Write([]byte{9, 8, 7})
	in := p.Packets(false)[packet.IDStartGame]()
	in.Marshal(protocol.NewReader(buf, 0, true))
	game := p.ConvertToLatest(in, nil)[0].(*packet.StartGame)
	if game.EntityRuntimeID != rid || game.EntityUniqueID != uid || buf.Len() != 0 {
		t.Fatal("incompatible start game")
	}
	b := new(bootstrap)
	for _, id := range []uint32{packet.IDLogin, packet.IDServerToClientHandshake, packet.IDPlayStatus} {
		b.capture(packet.Header{PacketID: id}, []byte{1}, nil, nil)
	}
	if len(b.frames) != 0 || b.spawn != nil {
		t.Fatal("non-world frames retained")
	}
	body := []byte{123, 3, 4}
	b.capture(packet.Header{PacketID: packet.IDStartGame}, body, nil, nil)
	body[0] = 45
	if b.frames[0][1] != 123 {
		t.Fatal("body aliased")
	}
	b.capture(packet.Header{PacketID: packet.IDStartGame}, body, nil, nil)
	if !b.invalid || b.start(nil, nil) == nil {
		t.Fatal("accepted duplicate start game")
	}
	if new(bootstrap).start(nil, nil) == nil {
		t.Fatal("accepted empty bootstrap")
	}
}

func TestTranslationPipe(t *testing.T) {
	for _, v := range []struct {
		size uint32
		body []byte
		fail bool
	}{
		{0xffffffff, []byte{7, 1}, false}, {0xfffffffe, nil, false}, {0, []byte{}, false}, {2, []byte{2, 3}, false}, {3, nil, true}, {limit + 1, nil, true},
	} {
		out := new(bytes.Buffer)
		response := binary.LittleEndian.AppendUint32(nil, v.size)
		tr := pipe{link: &link{reader: bytes.NewReader(append(response, 2, 3)), writer: out}}
		body, err := tr.call(1, 310, []byte{7, 1})
		if !bytes.Equal(out.Bytes(), []byte{1, 54, 1, 2, 0, 0, 0, 7, 1}) || (err != nil) != v.fail {
			t.Fatal(v, err)
		}
		if err == nil && (!bytes.Equal(body, v.body) || (body == nil) != (v.body == nil)) {
			t.Fatal(v, body)
		}
	}
	tr := pipe{link: &link{reader: bytes.NewReader([]byte{0, 0, 0, 0}), writer: io.Discard}}
	if _, err := tr.call(2, 2225, nil); err == nil {
		t.Fatal("invalid session acknowledgement")
	}
	if _, err := tr.call(0, 77, nil); !errors.Is(err, io.EOF) {
		t.Fatal("expected EOF")
	}
}

func TestHandshakeNeverRelayed(t *testing.T) {
	tr := new(pipe)
	for _, id := range []uint64{packet.IDLogin, packet.IDRequestNetworkSettings, packet.IDNetworkSettings, packet.IDClientToServerHandshake, packet.IDServerToClientHandshake, packet.IDSubClientLogin, 1024} {
		if tr.forward(nil, true, binary.AppendUvarint(nil, id)) == nil {
			t.Fatal("accepted", id)
		}
	}
	if tr.forward(nil, false, []byte{128}) == nil {
		t.Fatal("accepted truncated header")
	}
	if _, err := tr.call(0, 1024, nil); err == nil {
		t.Fatal("accepted subclient")
	}
	if _, err := tr.call(2, 2225, []byte{4}); err == nil {
		t.Fatal("accepted body on session open")
	}
}

func TestRedactedDiagnostics(t *testing.T) {
	err := stageError("relay", errors.New("connection information must not be logged"))
	if strings.Contains(err.Error(), "information") {
		t.Fatal("diagnostic not redacted")
	}
	if stageError("login", context.DeadlineExceeded).Error() != "login: timeout" {
		t.Fatal("timeout not classified")
	}
}

func TestLegacyPackNegotiation(t *testing.T) {
	for _, id := range []int32{859, 860, 898, 924, 944, 975, 1001, 2168} {
		p := wire{minecraft.DefaultProtocol, id}
		buf := new(bytes.Buffer)
		info := p.ConvertFromLatest(&packet.ResourcePacksInfo{}, nil)[0]
		info.Marshal(protocol.NewWriter(buf, 0))
		if (id < 2168 && buf.Len() != 23) || (id >= 2168 && buf.Len() != 22) {
			t.Fatal("info", id, buf.Len())
		}
		buf.Reset()
		stack := p.ConvertFromLatest(&packet.ResourcePackStack{BaseGameVersion: "*"}, nil)[0]
		stack.Marshal(protocol.NewWriter(buf, 0))
		if (id < 898 && buf.Len() != 11) || (id >= 898 && buf.Len() != 10) {
			t.Fatal("stack", id, buf.Len())
		}
		if id >= 2168 {
			continue
		}
		for _, response := range []byte{1, 2, 3, 4} {
			incoming := p.Packets(true)[packet.IDResourcePackClientResponse]()
			src := bytes.NewBuffer([]byte{response, 0, 0})
			incoming.Marshal(protocol.NewReader(src, 0, true))
			result := p.ConvertToLatest(incoming, nil)[0].(*packet.ResourcePackClientResponse)
			if src.Len() != 0 || result.Response != uint32(response-1) {
				t.Fatal("response", id, response)
			}
		}
	}
}

func TestRelayClosed(t *testing.T) {
	for _, err := range []error{
		context.Canceled, net.ErrClosed, io.EOF,
		errors.New("nethernet: SCTP transport closed"),
		errors.New("nethernet: DTLS transport entered unrecoverable state: closed"),
		errors.New("nethernet: ICE transport entered unrecoverable state: closed"),
		errors.New(`nethernet: data channel "ReliableDataChannel" closed by remote peer`),
		errors.New(`nethernet: data channel "UnreliableDataChannel" closed by remote peer`),
	} {
		if !relayClosed(&net.OpError{Op: "read", Err: err}) || !relayClosed(errors.Join(err, net.ErrClosed)) {
			t.Fatal("unexpected relay error", err)
		}
	}
}

func TestRelayFailure(t *testing.T) {
	for _, err := range []error{
		context.DeadlineExceeded, io.ErrUnexpectedEOF,
		errors.New("nethernet: SCTP transport closed: failure"),
		errors.New("nethernet: DTLS transport entered unrecoverable state: failed"),
		errors.New("nethernet: ICE transport entered unrecoverable state: failed"),
		errors.New(`nethernet: data channel "unknown" closed by remote peer`),
	} {
		if relayClosed(err) || relayClosed(errors.Join(net.ErrClosed, err)) {
			t.Fatal("masked relay failure", err)
		}
	}
}
