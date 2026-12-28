package main

import (
	"bytes"
	"context"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"io"
	"log/slog"
	"os"
	"os/exec"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/sandertv/gophertunnel/minecraft"
	"github.com/sandertv/gophertunnel/minecraft/nbt"
	"github.com/sandertv/gophertunnel/minecraft/protocol"
	"github.com/sandertv/gophertunnel/minecraft/protocol/login"
	"github.com/sandertv/gophertunnel/minecraft/protocol/packet"
)

type stats struct {
	PlayStatus                                                    []int32
	SettingsBytes                                                 int
	SentLogin                                                     bool
	Peers                                                         []uint64
	TextPackets                                                   int
	RuntimeID                                                     uint64
	SpawnedMS, ConfirmedMS                                        int64
	Client, Server                                                int
	Network, Mode                                                 string
	Up, Down, Rewrites, Dropped                                   int
	Settings, Login, Start, Spawn, Init                           bool
	Items, Chunks, Roundtrips, Unknown                            int
	Packs, PackChunks, AddonItems, AddonBlocks, AddonActors       int
	DuplicateItems, MissingBlockItems, BadRegistry                bool
	ActorEntries, AddonComponents, AddonCreative, InvalidItemRefs int
	WorldChecksum                                                 uint64
	Error                                                         string
}

type bridge struct {
	sync.Mutex
	stats
	to     io.WriteCloser
	from   io.Reader
	cancel context.CancelFunc
}

func (b *bridge) convert(up bool, data []byte) []byte {
	b.Lock()
	defer b.Unlock()
	raw, l := binary.Uvarint(data)
	if l <= 0 {
		panic("bad packet header")
	}
	id := uint16(raw & 1023)
	if up {
		if b.Mode == "settings" && id != packet.IDRequestNetworkSettings {
			b.cancel()
			return nil
		}
		if id == packet.IDLogin {
			b.SentLogin = true
		}
		b.Up++
		if id == packet.IDSetLocalPlayerAsInitialised {
			b.Init = true
		}
	} else {
		b.Down++
		switch id {
		case packet.IDDisconnect:
			if reason, n := binary.Varint(data[l:]); n > 0 {
				fmt.Fprintln(os.Stderr, "reason", reason)
			}
		case packet.IDNetworkSettings:
			b.Settings = true
			b.SettingsBytes = len(data) - l
			if b.Mode == "settings" {
				b.cancel()
				return nil
			}
		case packet.IDPlayStatus:
			if len(data)-l == 4 {
				b.PlayStatus = append(b.PlayStatus, int32(binary.BigEndian.Uint32(data[l:])))
			}
		case packet.IDResourcePackChunkData:
			b.PackChunks++
		case packet.IDStartGame:
			b.Start = true
		}
	}
	if b.Down < 12 || id == packet.IDDisconnect || id == packet.IDPlayStatus {
		fmt.Fprintln(os.Stderr, "packet", up, id, len(data)-l)
	}
	if b.to == nil {
		return data
	}
	var hdr [7]byte
	if up {
		hdr[0] = 1
	}
	binary.LittleEndian.PutUint16(hdr[1:], id)
	binary.LittleEndian.PutUint32(hdr[3:], uint32(len(data)-l))
	if _, e := b.to.Write(hdr[:]); e != nil {
		panic(e)
	}
	if len(data) > l {
		if _, e := b.to.Write(data[l:]); e != nil {
			panic(e)
		}
	}
	if _, e := io.ReadFull(b.from, hdr[:4]); e != nil {
		panic(e)
	}
	n := binary.LittleEndian.Uint32(hdr[:])
	if n == 0xffffffff {
		return data
	}
	if n == 0xfffffffe {
		b.Dropped++
		fmt.Fprintln(os.Stderr, "drop", up, id)
		return nil
	}
	if n > 32<<20 {
		panic("oversize")
	}
	out := make([]byte, l+int(n))
	copy(out, data[:l])
	if _, e := io.ReadFull(b.from, out[l:]); e != nil {
		panic(e)
	}
	if !bytes.Equal(data, out) {
		b.Rewrites++
	}
	return out
}

func (b *bridge) run(addr string) error {
	name, hold, radius := "CBLab", 0, 6
	if len(os.Args) == 9 {
		name = os.Args[6]
		hold, _ = strconv.Atoi(os.Args[7])
		radius, _ = strconv.Atoi(os.Args[8])
		if hold < 0 || hold > 15000 || radius < 5 || radius > 6 {
			return fmt.Errorf("invalid lab parameters")
		}
	}
	d := minecraft.Dialer{IdentityData: login.IdentityData{DisplayName: name}, ErrorLog: slog.Default(), DisconnectOnInvalidPackets: true}
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	b.cancel = cancel
	c, err := dial(ctx, d, addr, b.Network)
	if err != nil {
		return fmt.Errorf("login: %w", err)
	}
	defer func() { c.Close(); time.Sleep(1800 * time.Millisecond) }()
	b.Login = true
	if err = c.DoSpawnTimeout(24 * time.Second); err != nil {
		return fmt.Errorf("spawn: %w", err)
	}
	b.Spawn = true
	b.SpawnedMS = time.Now().UnixMilli()
	b.RuntimeID = c.GameData().EntityRuntimeID
	b.Items = len(c.GameData().Items)
	b.WorldChecksum = c.GameData().ServerBlockStateChecksum
	b.Packs = len(c.ResourcePacks())
	ids, names := map[int32]string{}, map[string]bool{}
	check := func(item protocol.ItemStack) bool {
		if item.NetworkID == 0 {
			return false
		}
		name, ok := ids[item.NetworkID]
		if !ok {
			b.InvalidItemRefs++
		}
		return ok && !strings.HasPrefix(name, "minecraft:")
	}
	for _, item := range c.GameData().Items {
		if item.RuntimeID == 0 || item.Name == "" {
			b.BadRegistry = true
		}
		if _, exists := ids[int32(item.RuntimeID)]; exists || names[item.Name] {
			b.DuplicateItems = true
		}
		ids[int32(item.RuntimeID)], names[item.Name] = item.Name, true
		if !strings.HasPrefix(item.Name, "minecraft:") {
			b.AddonItems++
			if item.ComponentBased && len(item.Data) > 0 {
				b.AddonComponents++
			}
		}
	}
	for _, block := range c.GameData().CustomBlocks {
		if !strings.HasPrefix(block.Name, "minecraft:") {
			b.AddonBlocks++
			if !names[block.Name] {
				b.MissingBlockItems = true
			}
		}
	}
	earliest := time.Now().Add(time.Duration(hold) * time.Millisecond)
	deadline := earliest.Add(9 * time.Second)
	next := time.Now().Add(800 * time.Millisecond)
	var want int32
	for time.Now().Before(deadline) {
		if time.Now().After(next) && want == 0 {
			if b.Roundtrips == 2 && b.Chunks > 0 && time.Now().After(earliest) {
				b.ConfirmedMS = time.Now().UnixMilli()
				return nil
			}
			if b.Roundtrips < 2 {
				want = int32(radius + b.Roundtrips)
				if err = c.WritePacket(&packet.RequestChunkRadius{ChunkRadius: want, MaxChunkRadius: uint8(want)}); err != nil {
					return err
				}
				if err = c.Flush(); err != nil {
					return err
				}
			}
		}
		_ = c.SetReadDeadline(time.Now().Add(300 * time.Millisecond))
		pk, e := c.ReadPacket()
		if e != nil {
			if strings.Contains(e.Error(), "deadline exceeded") {
				continue
			}
			return fmt.Errorf("world: %w", e)
		}
		switch p := pk.(type) {
		case *packet.InventoryContent:
			for _, entry := range p.Content {
				check(entry.Stack)
			}
			check(p.StorageItem.Stack)
		case *packet.CreativeContent:
			for _, group := range p.Groups {
				check(group.Icon)
			}
			for _, entry := range p.Items {
				if check(entry.Item) {
					b.AddonCreative++
				}
			}
		case *packet.AvailableActorIdentifiers:
			var actors struct {
				IDs []map[string]any `nbt:"idlist"`
			}
			if nbt.Unmarshal(p.SerialisedEntityIdentifiers, &actors) != nil || len(actors.IDs) == 0 {
				b.BadRegistry = true
			}
			b.ActorEntries += len(actors.IDs)
			seen := map[string]bool{}
			for _, actor := range actors.IDs {
				name, ok := actor["id"].(string)
				if !ok || name == "" || seen[name] {
					b.BadRegistry = true
				} else if !strings.HasPrefix(name, "minecraft:") {
					b.AddonActors++
				}
				seen[name] = true
			}
		case *packet.AddPlayer:
			b.Peers = append(b.Peers, p.EntityRuntimeID)
		case *packet.Text:
			b.TextPackets++
		case *packet.LevelChunk:
			b.Chunks++
		case *packet.Unknown:
			b.Unknown++
			if b.Unknown <= 5 {
				fmt.Fprintln(os.Stderr, "unknown", p.ID())
			}
		case *packet.ChunkRadiusUpdated:
			fmt.Fprintln(os.Stderr, "radius", p.ChunkRadius, "expected", want)
			if want > 0 && p.ChunkRadius == want {
				b.Roundtrips++
				want = 0
				next = time.Now().Add(900 * time.Millisecond)
			}
		case *packet.NetworkStackLatency:
			if p.NeedsResponse {
				if e = c.WritePacket(&packet.NetworkStackLatency{Timestamp: p.Timestamp}); e != nil {
					return e
				}
			}
		}
	}
	return fmt.Errorf("world confirmation timeout")
}

func main() {
	if len(os.Args) == 1 {
		fmt.Println(protocol.CurrentProtocol)
		return
	}
	server, err := strconv.Atoi(os.Args[1])
	if err != nil {
		panic(err)
	}
	b := &bridge{stats: stats{Client: protocol.CurrentProtocol, Server: server, Network: os.Args[3], Mode: os.Args[4]}}
	if b.Mode == "library" {
		cmd := exec.Command(os.Args[5], strconv.Itoa(b.Client), strconv.Itoa(b.Server))
		cmd.Stderr = os.Stderr
		if b.to, err = cmd.StdinPipe(); err != nil {
			panic(err)
		}
		if b.from, err = cmd.StdoutPipe(); err != nil {
			panic(err)
		}
		if err = cmd.Start(); err != nil {
			panic(err)
		}
		defer func() {
			b.to.Close()
			if err := cmd.Wait(); err != nil {
				panic(err)
			}
		}()
	}
	minecraft.CrossBindTest = b.convert
	err = b.run("127.0.0.1:" + os.Args[2])
	b.Lock()
	defer b.Unlock()
	if err != nil {
		b.Error = strings.SplitN(err.Error(), "0x", 2)[0]
	}
	if err = json.NewEncoder(os.Stdout).Encode(b.stats); err != nil {
		panic(err)
	}
}
