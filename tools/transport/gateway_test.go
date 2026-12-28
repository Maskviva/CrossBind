package main

import (
	"bytes"
	"encoding/binary"
	"errors"
	"io"
	"net"
	"strings"
	"sync"
	"testing"
	"time"
)

func TestTrustedSources(t *testing.T) {
	for _, invalid := range []string{"", "127.0.0.1", "0.0.0.0/0", "::1/128", "127.0.0.0/7", "192.168.0.1/24", "10.0.0.0/4", "172.16.0.0/11", "192.0.2.1/32", "127.0.0.1/32,", strings.Repeat("10.0.0.1/32,", 64) + "10.0.0.2/32"} {
		if _, err := sources(invalid); err == nil {
			t.Fatal("accepted invalid source", invalid)
		}
	}
	allow, err := sources("127.0.0.1/32, 192.168.2.0/24,10.1.0.0/16,172.16.0.0/12")
	if err != nil {
		t.Fatal(err)
	}
	for ip, ok := range map[string]bool{"127.0.0.1": true, "127.0.0.2": false, "192.168.2.33": true, "192.168.3.0": false, "172.31.1.10": true, "172.32.0.1": false, "10.1.3.4": true, "10.2.3.4": false, "::1": false} {
		if allow.accepts(&net.UDPAddr{IP: net.ParseIP(ip)}) != ok {
			t.Fatal(ip)
		}
	}
	if allow.accepts(&net.TCPAddr{IP: net.IPv4(127, 0, 0, 1)}) || allow.accepts(nil) {
		t.Fatal("accepted non-UDP address")
	}
}

func TestSourceFilterPrecedesRakNet(t *testing.T) {
	allow, _ := sources("10.0.0.1/32")
	conn, err := allow.ListenPacket("udp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	defer conn.Close()
	client, err := net.Dial("udp4", conn.LocalAddr().String())
	if err != nil {
		t.Fatal(err)
	}
	defer client.Close()
	if _, err = client.Write([]byte{1}); err != nil {
		t.Fatal(err)
	}
	if err = conn.SetReadDeadline(time.Now().Add(150 * time.Millisecond)); err != nil {
		t.Fatal(err)
	}
	_, _, err = conn.ReadFrom(make([]byte, 32))
	if timeout, ok := err.(net.Error); !ok || !timeout.Timeout() {
		t.Fatal("untrusted datagram reached listener", err)
	}
}

func TestOnlyLocalBackendAndSamePort(t *testing.T) {
	localOnly, _ := sources("127.0.0.1/32")
	lan, _ := sources("192.168.0.0/24")
	for _, c := range []struct {
		ip, port, front, back string
		allow                 trusted
	}{
		{"0.0.0.0", "19132", "127.0.0.1:19132", "127.0.0.1:19132", localOnly},
		{"0.0.0.0", "32225", "0.0.0.0:32225", "127.0.0.1:32225", lan},
		{"127.0.0.1", "32225", "127.0.0.1:32225", "127.0.0.1:32225", localOnly},
		{"127.0.0.1", "32225", "", "", lan},
		{"192.0.2.10", "32225", "", "", lan},
		{"0.0.0.0", "0", "", "", lan},
	} {
		front, back, err := endpoints(c.ip, c.port, c.allow)
		if front != c.front || back != c.back || (err == nil) != (c.front != "") {
			t.Fatal(c, front, back, err)
		}
	}
}

func TestOfflinePlayerIsolation(t *testing.T) {
	addr := &net.UDPAddr{IP: net.IPv4(127, 0, 0, 1), Port: 19999}
	a := offlinePlayer(addr, "Operator")
	addr.Port++
	if a.Validate() != nil || a.XUID != "" || a.TitleID != "" || !strings.HasPrefix(a.DisplayName, "CB") || a != offlinePlayer(addr, "OPERATOR") {
		t.Fatal("offline alias not stable or carries identity data")
	}
	b := offlinePlayer(addr, "Guest")
	addr.IP = net.IPv4(127, 0, 0, 2)
	c := offlinePlayer(addr, "Operator")
	if a.Identity == b.Identity || a.Identity == c.Identity || a.DisplayName == b.DisplayName || a.DisplayName == c.DisplayName {
		t.Fatal("aliases collided")
	}
}

func TestConcurrentTranslationFrames(t *testing.T) {
	a, b := net.Pipe()
	defer a.Close()
	defer b.Close()
	deadline := time.Now().Add(5 * time.Second)
	a.SetDeadline(deadline)
	b.SetDeadline(deadline)
	shared := &link{reader: a, writer: a}
	done := make(chan error, 1)
	go func() {
		var data [12]byte
		for range 80 {
			if _, err := io.ReadFull(b, data[:]); err != nil {
				done <- err
				return
			}
			if !bytes.Equal(data[4:11], []byte{1, 54, 1, 1, 0, 0, 0}) || uint32(data[11]) != binary.LittleEndian.Uint32(data[:4]) {
				done <- errors.New("interleaved session frame")
				return
			}
			if _, err := b.Write([]byte{1, 0, 0, 0, data[11]}); err != nil {
				done <- err
				return
			}
		}
		done <- nil
	}()
	var wg sync.WaitGroup
	for key := uint32(1); key <= 4; key++ {
		wg.Go(func() {
			tr := pipe{link: shared, key: key}
			for range 20 {
				result, err := tr.call(1, 310, []byte{byte(key)})
				if err != nil || !bytes.Equal(result, []byte{byte(key)}) {
					t.Error("wrong response", key, result, err)
					return
				}
			}
		})
	}
	wg.Wait()
	if err := <-done; err != nil {
		t.Fatal(err)
	}
}

func TestPipeFailureOnlyAfterFraming(t *testing.T) {
	failures := 0
	tr := pipe{link: &link{reader: bytes.NewReader(nil), writer: io.Discard, failed: func() { failures++ }}, key: 5}
	if _, err := tr.call(1, 1024, nil); err == nil || failures != 0 {
		t.Fatal("local validation stopped shared pipe")
	}
	if _, err := tr.call(2, 859, nil); !errors.Is(err, io.EOF) || failures != 1 {
		t.Fatal("framing failure did not stop transport")
	}
}
