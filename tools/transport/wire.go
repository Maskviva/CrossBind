package main

import (
	"github.com/sandertv/gophertunnel/minecraft"
	"github.com/sandertv/gophertunnel/minecraft/protocol"
	"github.com/sandertv/gophertunnel/minecraft/protocol/packet"
)

type wire struct {
	minecraft.Protocol
	version int32
}

func (w wire) ID() int32 { return w.version }

type oldSettings struct{ packet.NetworkSettings }

func (s *oldSettings) Marshal(r protocol.IO) {
	r.Uint16(&s.CompressionThreshold)
	r.Uint16(&s.CompressionAlgorithm)
	r.Bool(&s.ClientThrottle)
	r.Uint8(&s.ClientThrottleThreshold)
	r.Float32(&s.ClientThrottleScalar)
}

type oldInfo struct{ packet.ResourcePacksInfo }

func (s *oldInfo) Marshal(r protocol.IO) {
	r.Bool(&s.TexturePackRequired)
	r.Bool(&s.HasAddons)
	r.Bool(&s.HasScripts)
	r.Bool(&s.ForceDisableVibrantVisuals)
	r.UUID(&s.WorldTemplateUUID)
	r.String(&s.WorldTemplateVersion)
	var count uint16
	r.Uint16(&count)
	if count != 0 || len(s.TexturePacks) != 0 {
		r.InvalidValue(count, "texture packs", "custom packs unsupported")
	}
}

type oldStack struct{ packet.ResourcePackStack }

func (s *oldStack) Marshal(r protocol.IO) {
	r.Bool(&s.TexturePackRequired)
	var behaviours uint32
	r.Varuint32(&behaviours)
	if behaviours != 0 {
		r.InvalidValue(behaviours, "behaviour packs", "custom packs unsupported")
	}
	protocol.Slice(r, &s.TexturePacks)
	r.String(&s.BaseGameVersion)
	protocol.SliceUint32Length(r, &s.Experiments)
	r.Bool(&s.ExperimentsPreviouslyToggled)
	includeEditor := s.EditorPackTypes != 0
	r.Bool(&includeEditor)
}

type oldResponse struct {
	packet.ResourcePackClientResponse
}

func (s *oldResponse) Marshal(r protocol.IO) {
	id := byte(s.Response + 1)
	r.Uint8(&id)
	if id < 1 || id > 4 {
		r.UnknownEnumOption(id, "pack response")
		return
	}
	s.Response = uint32(id - 1)
	var count uint16
	r.Uint16(&count)
	if count != 0 || len(s.PacksToDownload) != 0 {
		r.InvalidValue(count, "requested packs", "custom packs unsupported")
	}
}

type spawnIDs struct{ packet.StartGame }

func (s *spawnIDs) Marshal(r protocol.IO) {
	r.ActorUniqueID(&s.EntityUniqueID)
	r.ActorRuntimeID(&s.EntityRuntimeID)
	var tail []byte
	r.Bytes(&tail)
}

func (w wire) Packets(listener bool) packet.Pool {
	p := w.Protocol.Packets(listener)
	if listener && w.version < 2168 {
		p[packet.IDResourcePackClientResponse] = func() packet.Packet { return new(oldResponse) }
	}
	if !listener && w.version < 2259 {
		p[packet.IDStartGame] = func() packet.Packet { return new(spawnIDs) }
		p[packet.IDNetworkSettings] = func() packet.Packet { return new(oldSettings) }
	}
	return p
}

func (w wire) ConvertToLatest(pk packet.Packet, c *minecraft.Conn) []packet.Packet {
	if s, ok := pk.(*oldResponse); ok {
		return []packet.Packet{&s.ResourcePackClientResponse}
	}
	if s, ok := pk.(*spawnIDs); ok {
		return []packet.Packet{&s.StartGame}
	}
	if s, ok := pk.(*oldSettings); ok {
		return []packet.Packet{&s.NetworkSettings}
	}
	return w.Protocol.ConvertToLatest(pk, c)
}

func (w wire) ConvertFromLatest(pk packet.Packet, c *minecraft.Conn) []packet.Packet {
	if s, ok := pk.(*packet.ResourcePacksInfo); ok && w.version < 2168 {
		return []packet.Packet{&oldInfo{*s}}
	}
	if s, ok := pk.(*packet.ResourcePackStack); ok && w.version < 898 {
		return []packet.Packet{&oldStack{*s}}
	}
	if s, ok := pk.(*packet.NetworkSettings); ok && w.version < 2259 {
		return []packet.Packet{&oldSettings{*s}}
	}
	return w.Protocol.ConvertFromLatest(pk, c)
}
