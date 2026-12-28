package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"github.com/sandertv/gophertunnel/minecraft/protocol"
	"github.com/sandertv/gophertunnel/minecraft/protocol/packet"
	"os"
)

type Row struct {
	Id      uint32
	Up      bool
	Data    []byte
	Shield  int32
	Version int
}

var server = packet.NewServerPool()
var client = packet.NewClientPool()

func decode(row Row) (ok bool) {
	defer func() {
		if recover() != nil {
			ok = false
		}
	}()
	f := server[row.Id]
	if row.Up {
		f = client[row.Id]
	}
	if f == nil {
		return false
	}
	b := bytes.NewBuffer(row.Data)
	r := protocol.NewReader(b, row.Shield, false)
	p := f()
	p.Marshal(r)
	return b.Len() == 0
}

func main() {
	decoder := json.NewDecoder(os.Stdin)
	good, bad := map[uint32]int{}, map[uint32]int{}
	for decoder.More() {
		var row Row
		if err := decoder.Decode(&row); err != nil {
			panic(err)
		}
		if row.Version != protocol.CurrentProtocol {
			panic("wrong target decoder")
		}
		if decode(row) {
			good[row.Id]++
		} else {
			bad[row.Id]++
		}
	}
	fmt.Printf("v%d decoded=%v invalid=%v\n", protocol.CurrentProtocol, good, bad)
	if len(bad) > 0 {
		os.Exit(1)
	}
}
