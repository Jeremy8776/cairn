# Third-party work

## everest-max-linux

The keyboard commands in `src/protocol/`, the order of the picture transfer in `src/device.rs`, and the
WebSocket handshake and framing in `src/obs.rs` are ported from
[everest-max-linux](https://github.com/AnnoyedDev/everest-max-linux) at commit
`ccb6c826e46ef60c4d6b78635575cc3e26e82512`, under this licence:

MIT License

Copyright (c) 2026 AnnoyedDev

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## everest-mac

The order of the lights in the side strips (`src/live.rs`) and of the packets in a frame
(`src/protocol/lighting.rs`) come from [everest-mac](https://github.com/alouisy/everest-mac) at commit
`955e5c70d60546b11fb7d6aa4cba3359b3241592`. Its firmware check and its way of matching replies were read for
facts. None of its pictures are used. Its licence has the same terms as the one above, with this notice:

MIT License

Copyright (c) 2026 the Everest for macOS contributors

The permission notice above ("Permission is hereby granted ...") applies to it word for word.

## Inter

The digits and labels in `src/dash/signs.rs` are small bitmaps made from [Inter](https://github.com/rsms/inter) Medium,
Copyright 2020 The Inter Project Authors, under the [SIL Open Font License 1.1](https://openfontlicense.org).

## Read for facts only

No code was taken from [mountain-keyboard-daemon](https://github.com/megahbite/mountain-keyboard-daemon). It was read
for the clock and gauge packets.

"Mountain", "Everest" and "Base Camp" belong to their owner. Cairn has no connection to them.
