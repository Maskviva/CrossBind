package main

import (
	"encoding/binary"
	"errors"
	"io"
	"sync"

	"github.com/sandertv/gophertunnel/minecraft"
	"github.com/sandertv/gophertunnel/minecraft/protocol/packet"
)

const limit = 32 << 20

type link struct {
	sync.Mutex
	reader io.Reader
	writer io.Writer
	failed func()
}

type pipe struct {
	*link
	key       uint32
	backend   *minecraft.Conn
	runtimeID uint64
}

func (tr *pipe) call(kind byte, id uint16, body []byte) (result []byte, err error) {
	if kind > 3 || (kind < 2 && id > 1023) || (kind >= 2 && len(body) != 0) || (kind == 3 && id != 0) {
		return nil, errors.New("invalid translation request")
	}
	if len(body) > limit {
		return nil, errors.New("packet too large")
	}
	tr.Lock()
	defer tr.Unlock()
	defer func() {
		if err != nil && tr.failed != nil {
			tr.failed()
		}
	}()
	var data [11]byte
	header := data[4:]
	frame := header
	if tr.key != 0 {
		binary.LittleEndian.PutUint32(data[:4], tr.key)
		frame = data[:]
	}
	header[0] = kind
	binary.LittleEndian.PutUint16(header[1:], id)
	binary.LittleEndian.PutUint32(header[3:], uint32(len(body)))
	if err := writeFull(tr.writer, frame); err != nil {
		return nil, err
	}
	if len(body) > 0 {
		if err := writeFull(tr.writer, body); err != nil {
			return nil, err
		}
	}
	if _, err := io.ReadFull(tr.reader, header[:4]); err != nil {
		return nil, err
	}
	size := binary.LittleEndian.Uint32(header[:])
	if kind >= 2 && size != 0xffffffff {
		return nil, errors.New("invalid session acknowledgement")
	}
	switch size {
	case 0xffffffff:
		return body, nil
	case 0xfffffffe:
		return nil, nil
	}
	if size > limit {
		return nil, errors.New("invalid response length")
	}
	out := make([]byte, size)
	_, err = io.ReadFull(tr.reader, out)
	return out, err
}

func writeFull(w io.Writer, data []byte) error {
	n, err := w.Write(data)
	if err == nil && n != len(data) {
		return io.ErrShortWrite
	}
	return err
}

func (tr *pipe) forward(dst *minecraft.Conn, up bool, raw []byte) error {
	id, n := binary.Uvarint(raw)
	if n <= 0 || id > 1023 {
		return errors.New("invalid packet header or subclient")
	}
	switch id {
	case packet.IDLogin, packet.IDRequestNetworkSettings, packet.IDNetworkSettings, packet.IDServerToClientHandshake, packet.IDClientToServerHandshake, packet.IDSubClientLogin:
		return errors.New("unexpected handshake packet")
	}
	kind := byte(0)
	if up {
		kind = 1
	}
	body, err := tr.call(kind, uint16(id), raw[n:])
	if err != nil {
		return err
	}
	if body == nil {
		return nil
	}
	frame := make([]byte, n+len(body))
	copy(frame, raw[:n])
	copy(frame[n:], body)
	_, err = dst.Write(frame)
	return err
}
