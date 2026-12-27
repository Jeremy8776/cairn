// The dashes: pages that the PC describes and the dial draws, added to Mountain's own dial program.
//
// The PC fills a small memory on the dial (the board) with values, signs and pages, 14 bytes at a time.
// The dial draws the page it is on from there. A turn is the volume, and shows the page of the volume for a
// while. A press goes to the next page, and two go to the first. None of it needs the PC.
// The layout of the board is in README.md. Cairn's side is src/dash/.
//
// Four calls of Mountain's are changed: "redraw the screen" in the main loop, every 3 ms, comes to dash()
// first, "the dial was turned", "pressed once" and "pressed twice" to handled(). Without our pages all pass on.
//
// Rules this file must keep:
// - It never touches the update code, interrupts, the watchdog or the start-up.
// - Every loop has a fixed end, and one call draws one small piece only.
// - What the PC sends is never trusted: paint() bounds every write, and every place on the board is
//   either bounded by peek() or too small a number to leave it.
// - Memory of our own is above the end of Mountain's. It keeps its content over a watchdog restart, so
//   nothing in it is trusted until the sum over the pages is right.

typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned int u32;

// What the PC sends: the 20 bytes of the keyboard's unused equaliser command. They come one every 3 ms.
// The top bit of all 20 is the same and turns over with every parcel, so a half-new one is seen as such.
#define SENT ((volatile u8 *)0x20000960)
#define PARCEL 20
#define MARK 0x35
#define LOAD 14 // bytes for the board in one parcel

// Mountain's own state of the screen.
#define SCREEN ((volatile u8 *)0x200000C4) // which screen is up, and which one to come back to
#define TURN SCREEN[2]                     // low half: turned on, high half: turned back
#define DIGITS SCREEN[3]                   // set to 0 whenever a screen is drawn afresh
#define RING SCREEN[4]
#define RING_COLOUR (*(volatile u32 *)0x20000104)
#define VOLUME (*(volatile u8 *)0x20000086) // as TURN: goes to the keyboard within 3 ms, which makes it a step
#define MOVING (*(volatile u8 *)0x20000084) // 0xFB while a picture is being received
#define FIRST_FIGURE 0x61                   // the five PC figure screens are 0x61 to 0x65
#define MOST_PAGES 5                        // one on each of them
#define OUR_FACE 0xDA                       // our values in DIGITS: what is on the screen is ours,
#define STALE 0xD9                          // or it is, but has to be drawn again

#define MOST_ITEMS 24 // on one page
struct Ours {
    u32 busy;    // BUSY while we work. Found set on arrival: the last time never came back.
    u16 age;     // calls since the last parcel
    u8 phase;    // top bit of the last parcel
    u8 good;     // GOOD: the sum over the pages is right
    u8 item;     // being drawn, of this page
    u8 row;      // lines of it already done
    u8 page;     // on the screen
    u16 still;   // calls since the last turn, up to NEVER
    u16 shown[MOST_ITEMS]; // the value each item of this page was drawn with
};
#define OURS ((struct Ours *)0x20003000)
#define LINE ((u16 *)0x20003060)  // one line of pixels: too much for the stack
#define BOARD ((u8 *)0x20003240)
#define BOARD_SIZE 0xDC0 // to the end of the chip's memory
#define BUSY 0xB05EDA54
#define GOOD 0x6D
#define NEVER 0xFFFF
#define TOO_OLD 4000 // calls, about 12 seconds

// The board. The values and the history change all the time. The rest is covered by the sum.
struct Item {
    u8 kind; // see enum, and for a sign: how many places << 3, where it stands << 5, twice the size << 7
    u8 x, y, wide, high;
    u8 value;    // which of VALUES. An item without one takes one that never changes
    u16 on, off; // colours. HEAT as `on`: green to red with the value
    u16 data;    // sign: place of its picture. graph: place of the history | step << 8
};
struct Pages {
    u32 sum;   // over all that follows
    u16 end;   // place on the board where the pages end
    u8 length; // of the history, in steps
    u8 count;
    u8 starts[8];        // the first item of each page, then of the volume's, and one more for the end
    struct Item items[]; // the first 255 are on the board in any case
};
enum { BAR, SIGN, GRAPH, ARC, FILM };
#define VALUES ((const u16 *)BOARD) // the first 256 are on the board in any case
#define PAGES_AT 0x100
#define PAGES ((const struct Pages *)(BOARD + PAGES_AT))
#define HEAT 1
#define NO_FIGURE 1000 // a value from here on is not shown
#define HOLD VALUES[17] // calls that the page of the volume stays after the last turn. 0: it never comes

// Mountain's routines, at their addresses in dial program version 24 (dash.ld).
void stock_redraw(void);
void stock_turned(void);
void stock_pressed(void);
void stock_menu(void);
// Where Mountain's three calls to handled() go back to tells them apart: 0x7030 after "pressed twice", 0x703e
// after "pressed", 0xc5f6 after "turned". A build with other places fails, see build.py.
#define WAS_TURNED(from) ((from) >> 15)
#define WAS_TWICE(from) (!((from) & 2))
void stock_draw(const u16 *pixels, u32 bytes, u32 x, u32 y, u32 wide, u32 high);
void stock_draw_stored(u32 from, u32 bytes, u32 x, u32 y, u32 wide, u32 high, u32 mode, u32 colour);
u32 stock_divide(u32 a, u32 b);
void stock_fetch(u32 from, u32 bytes); // from the picture store to FETCHED, 128 bytes at most

// A film: frames made of letters, kept in the store where the dial's own picture goes. Its value is the frame,
// and the tone times 256. The layout is in README.md. Nothing in the store can make it write past LINE.
#define FILMS 0x576000
#define FETCHED ((const u16 *)0x200007F8)
#define ROW_LETTERS 28
struct Letters {
    u32 eight[4]; // four bits each, the first one lowest
};

#define WIDE 240
#define HIGH 204
#define PIECE 8 // lines in one call, and twice as many of a film

#define APART __attribute__((noinline)) // smaller as a routine of its own, or gives its stack back before Mountain draws

APART static u32 peek(u32 place) { return place < BOARD_SIZE ? BOARD[place] : 0; }

// The colour between `under` (0) and `over` (32).
APART static u32 mix(u32 over, u32 under, int part) {
    if (part <= 0) return under;
    if (part >= 32) return over;
    over = (over | over << 16) & 0x07E0F81F;
    under = (under | under << 16) & 0x07E0F81F;
    under = (under + ((over - under) * part >> 5)) & 0x07E0F81F;
    return (under | under >> 16) & 0xFFFF;
}

// Green when low, yellow half way, red when high.
static u32 heat(u32 value) {
    u32 red = 6 + (value >> 1), green = 104 - value;
    if (red > 29) red = 29;
    if (green > 44) green = 44;
    return red << 11 | green << 5 | 7;
}

// What a piece is drawn from, worked out once per call.
struct Plan {
    struct Item is;
    u32 value, row;
    int across, down; // graph: the length of the history. arc: the direction of its end, 4096 long
    int lead;         // sign: empty pixels before the first digit
    u32 count, cell;  // sign: digits, and the width of one
    u8 digit[4];
};

#define SKIP 0x10000 // leave this pixel as it is

// A sign has two bits for each pixel, top left first, and an empty edge. Twice the size is smoothed.
static u32 sign_bits(const struct Plan *p, u32 at, int x, int y) {
    u32 k = y * p->is.wide + x;
    return peek(at + (k >> 2)) >> (k & 3) * 2 & 3;
}

static u32 sign_pixel(const struct Plan *p, int x) {
    x -= p->lead;
    u32 place = 0;
    while (x >= (int)p->cell && place < 3) x -= p->cell, place++;
    if (x < 0 || place >= p->count) return p->is.off;
    u32 at = p->is.data + p->digit[place] * ((p->is.wide * p->is.high + 3) >> 2);
    int y = p->row, part;
    if (p->is.kind >> 7) {
        int near_x = x >> 1, near_y = y >> 1, far_x = near_x + (x & 1) * 2 - 1, far_y = near_y + (y & 1) * 2 - 1;
        part = 9 * sign_bits(p, at, near_x, near_y) + 3 * sign_bits(p, at, far_x, near_y) +
               3 * sign_bits(p, at, near_x, far_y) + sign_bits(p, at, far_x, far_y) - 8;
    } else {
        part = 11 * sign_bits(p, at, x, y);
    }
    return mix(p->is.on, p->is.off, part);
}

static int sample(const struct Plan *p, int back) {
    int at = p->value - back;
    if (at < 0) at += p->across;
    return peek((p->is.data & 0xFF) + at * (p->is.data >> 8));
}

// History as a filled curve, the newest on the right, four pixels from one value to the next.
static u32 graph_pixel(const struct Plan *p, int x) {
    int back = (p->is.wide - 1 - x) >> 2, part = (p->is.wide - 1 - x) & 3;
    int a = sample(p, back), b = sample(p, back + 1), scale = p->is.high * 41;
    int above = ((a * (4 - part) + b * part) * scale >> 11) - (int)(p->is.high - 1 - p->row) * 8; // in eighths
    if (above <= 0) return p->row == (u32)p->is.high - 1 ? p->is.off : 0;
    int steep = (a > b ? a - b : b - a) * scale >> 11;
    return mix(above < 20 + (steep >> 2) ? p->is.on : p->is.off, 0, above * 4);
}

// How much of a pixel is inside a circle, 0 to 32. `by` is the difference of the squares.
APART static int edge(int by, int radius) {
    by += 4 * radius;
    if (by <= 0) return 0;
    return by >= 8 * radius ? 32 : (int)stock_divide(by * 4, radius);
}

// Three quarters of a ring, open at the bottom. Distances are in halves of a pixel.
static u32 arc_pixel(const struct Plan *p, int x) {
    int outer = p->is.wide, inner = p->is.high;
    x = 2 * (x - outer) + 1;
    int y = 2 * ((int)p->row - outer) + 1, far = x * x + y * y;
    int out = edge(4 * outer * outer - far, outer), in = edge(far - 4 * inner * inner, inner);
    int gap = ((x < 0 ? -x : x) - y) * 11 + 16;
    if (in < out) out = in;
    if (gap < out) out = gap;
    if (out <= 0) return SKIP;
    // Past the end of the value? In the same half the side of the end tells, else the half does.
    int right = x >= 0, reach = p->value >= 50, lit;
    if (right != reach) lit = reach * 32;
    else lit = ((x * p->down - y * p->across) >> 8) + 16;
    return mix(mix(p->is.on, p->is.off, lit), 0, out);
}

static u32 pixel(const struct Plan *p, u32 x) {
    switch (p->is.kind & 7) {
    case BAR: return x < p->count ? p->is.on : p->is.off;
    case SIGN: return sign_pixel(p, x);
    case GRAPH: return graph_pixel(p, x);
    case ARC: return arc_pixel(p, x);
    }
    return LINE[x]; // a film, already there
}

static void plan(struct Plan *p) {
    u32 value = p->value, kind = p->is.kind;
    p->lead = 0;
    if (p->is.on == HEAT) p->is.on = heat(value > 100 ? 100 : value);
    switch (kind & 7) {
    case BAR:
        p->count = value > 100 ? 0 : value * p->is.wide * 41 >> 12;
        break;
    case SIGN: {
        u32 places = kind >> 3 & 3, stands = kind >> 5 & 3;
        p->cell = p->is.wide << (kind >> 7);
        p->digit[0] = 0;
        p->count = 1;
        if (!places) break;
        p->count = 0;
        if (value >= NO_FIGURE) break;
        for (u32 i = places; i--;) {
            u32 tens = stock_divide(value, 10);
            p->digit[i] = value - tens * 10;
            value = tens;
        }
        u32 skip = 0; // noughts in front, unless they are wanted (stands 3)
        while (stands != 3 && skip < places - 1 && !p->digit[skip]) skip++;
        p->count = places - skip;
        for (u32 i = 0; i < p->count; i++) p->digit[i] = p->digit[i + skip];
        if (stands < 3) p->lead = skip * p->cell * stands >> 1; // 0 left, 1 middle, 2 right
        break;
    }
    case GRAPH: p->across = PAGES->length; break;
    case ARC: { // from the lower left, 2.7 degrees for each percent
        int x = -2896, y = 2896;
        if (value > 100) p->value = value = 0;
        while (value--) {
            int turned = (x * 16366 - y * 772) >> 14;
            y = (y * 16366 + x * 772) >> 14;
            x = turned;
        }
        p->across = x;
        p->down = y;
    }
    }
}

// One line of a frame: first which letters are in its row, then this line of every letter, with their colours.
static void film(u32 value, u32 row) {
    stock_fetch(FILMS + (((value & 0xFF) * 24 + (row >> 3)) << 4), sizeof(struct Letters));
    struct Letters letters = *(const struct Letters *)FETCHED;
    stock_fetch(FILMS + (((value >> 8) * 8 + (row & 7)) << 6), 64);
    u16 *to = LINE;
    for (u32 i = 0; i < ROW_LETTERS; i++) {
        const u16 *letter = FETCHED + (letters.eight[i >> 3] >> (i & 7) * 4 & 15) * 2;
        u32 bits = letter[1];
        for (u32 k = 0; k < 6; k++, bits >>= 1) *to++ = bits & 1 ? *letter : 0;
    }
}

// Lines of one item, from OURS->row on.
static void paint(struct Plan *p) {
    u32 wide = p->is.wide, high = p->is.high, left = p->is.x, top = p->is.y, kind = p->is.kind & 7;
    if (kind == SIGN) {
        u32 places = p->is.kind >> 3 & 3;
        wide = p->cell * (places ? places : 1);
        high <<= p->is.kind >> 7;
    }
    if (kind == ARC) {
        left -= wide; // the place is the middle
        top -= wide;
        wide = high = wide * 2;
    }
    for (u32 piece = kind == FILM ? 0 : PIECE; piece < 2 * PIECE; piece++) { // a film goes twice as fast
        u32 run = 0, x = 0;
        p->row = OURS->row;
        if (kind == FILM) {
            film(p->value, p->row);
            if (left + wide <= WIDE) x = run = wide; // the whole line at once, which is twice as fast
        }
        for (; x <= wide; x++) {
            u32 at = left + x, colour = x < wide && at < WIDE ? pixel(p, x) : SKIP;
            if (colour != SKIP) {
                LINE[run++] = colour;
            } else if (run) {
                if (top + p->row < HIGH) stock_draw(LINE, run * 2, at - run, top + p->row, run, 1);
                run = 0;
            }
        }
        if (++OURS->row >= high) {
            OURS->row = 0;
            return;
        }
    }
}

static void check(void) {
    u32 end = PAGES->end, sum = end;
    for (u32 i = PAGES_AT + 4; i < end && i < BOARD_SIZE; i++) sum = sum * 31 + BOARD[i];
    u32 good = sum == PAGES->sum && PAGES->count - 1u < MOST_PAGES ? GOOD : 0;
    if (OURS->good != good && DIGITS == OUR_FACE) DIGITS = STALE; // draw it all afresh
    OURS->good = good;
}

// Takes a parcel in when all of it is there. The keyboard repeats the last one for ever, also after the
// dial restarts, so one with the same top bit as the last is old.
APART static void take(void) {
    u8 got[PARCEL];
    u32 sum = 0, phase = 0, i;
    for (i = 0; i < PARCEL; i++) {
        u32 now = SENT[i];
        if (!i) phase = now >> 7;
        if (now >> 7 != phase) return;
        got[i] = now & 0x7F;
        if (i != 3) sum += got[i] * (i + 1);
    }
    if (phase == OURS->phase || (sum & 0x7F) != got[3]) return;
    OURS->phase = phase;
    OURS->age = 0;
    u32 place = got[1] | got[2] << 7;
    if (place > BOARD_SIZE - LOAD) return;
    u32 bits = 0, have = 0, seven = 4;
    for (i = 0; i < LOAD; i++) { // 16 times 7 bits, lowest first, are 14 bytes
        while (have < 8) {
            bits |= got[seven++] << have;
            have += 7;
        }
        BOARD[place + i] = bits;
        bits >>= 8;
        have -= 8;
    }
    if (place + LOAD > PAGES_AT) check();
}

APART static void go_to(u32 page) {
    SCREEN[0] = SCREEN[1] = FIRST_FIGURE + page;
    DIGITS = STALE;
}

// One piece of the page: the rest of the item being drawn, or the first one whose value changed.
APART static void draw(u32 page) {
    u32 i;
    if (OURS->still < HOLD) page = PAGES->count;
    const u8 *start = PAGES->starts + page;
    const struct Item *items = PAGES->items + start[0];
    u32 count = start[1] - start[0];
    if (count > MOST_ITEMS) return;
    if (DIGITS != OUR_FACE || OURS->page != page) {
        DIGITS = OUR_FACE;
        OURS->page = page;
        OURS->row = 0;
        for (i = 0; i < MOST_ITEMS; i++) OURS->shown[i] = NEVER;
    }
    if (!OURS->row) {
        for (i = 0; i < count && OURS->shown[i] == (VALUES[items[i].value] & 0x7FFF); i++) {}
        if (i == count) return;
        OURS->item = i;
        OURS->shown[i] = VALUES[items[i].value] & 0x7FFF;
    }
    struct Plan p;
    p.is = items[OURS->item];
    p.value = OURS->shown[OURS->item];
    plan(&p);
    paint(&p);
}

// Gives the screen back: Mountain's picture for it, then its own routine draws the figure afresh.
static void give_back(u32 page) {
    stock_draw_stored(0x258000 + page * 0x18000, WIDE * HIGH * 2, 0, 0, WIDE, HIGH, 1, RING_COLOUR);
    DIGITS = 0;
    RING = 0;
    volatile u8 *figures = SCREEN + 0x48 + page;
    figures[0] = ~figures[5]; // drawn last, and to draw now
}

// While the PC sends, our first page is home: every screen of Mountain's gives way to it, and so does a figure
// screen that has no page. That goes for the screensaver too, which Mountain never starts on a figure screen.
void dash(void) {
    u32 page = SCREEN[0] - FIRST_FIGURE;
    if ((SENT[0] & 0x7F) == MARK && OURS->busy != BUSY) {
        OURS->busy = BUSY;
        take();
        u32 still = OURS->still + 1;
        if (still <= NEVER) OURS->still = still;
        int live = OURS->good == GOOD && OURS->age < TOO_OLD;
        if (live) {
            OURS->age++;
            if (page >= PAGES->count) go_to(0);
            else if (MOVING != 0xFB) draw(page);
        }
        OURS->busy = 0;
        if (live) return;
    }
    if (page < MOST_PAGES && DIGITS - (u32)STALE < 2) {
        if (MOVING == 0xFB) return;
        give_back(page);
    }
    stock_redraw();
}

// The dial was turned, pressed once and not a second time, or pressed twice. While our page is up a turn is the
// volume, as on Mountain's own volume screen, a press brings the next page, and two bring the first one. Else
// Mountain's program decides. All calls come here, as there is no room for more ways in.
void handled(void) {
    u32 screen = SCREEN[0], from = (u32)__builtin_return_address(0);
    if (screen < FIRST_FIGURE || DIGITS - (u32)STALE > 1) {
        if (WAS_TURNED(from)) stock_turned();
        else if (WAS_TWICE(from)) stock_menu();
        else stock_pressed();
    } else if (WAS_TURNED(from)) {
        VOLUME |= TURN;
        OURS->still = 0;
    } else {
        screen -= FIRST_FIGURE - 1; // the next page
        go_to(screen >= PAGES->count || WAS_TWICE(from) ? 0 : screen);
        OURS->still = NEVER;
    }
}
