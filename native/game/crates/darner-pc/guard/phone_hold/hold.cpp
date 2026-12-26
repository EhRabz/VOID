// The character holds the phone sideways while a program shows on it sideways (App Maker's "Project sideways").
//
// The game has a pose (SIDEWAYS below) that the phone is turned in from here: the phone hangs on a bone of the hand, with a place and a direction of
// its own, and these are changed. The game stands the hand on the phone in its own way meanwhile, so once it has made up the character's bones the
// right arm is laid anew: hand on the phone, elbow and shoulder after it (arm.h). The numbers were found in the running game.
//
// Both engines have this file; it knows nothing of either. `void_hold_step` is called on the game's script thread; `lay_arm` on whichever thread the
// game makes up bones. Off for the session as soon as the game refuses anything.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <stdio.h>
#include "arm.h"

struct Pose { int32_t state; uint32_t hash; };
static const Pose SIDEWAYS = {9, 0x44BEE6A3};
// How somebody holds it.
struct Way {
    float turn[3], move[3];                             // the phone in the hand: degrees about its three axes one after the other, and metres
    Hold hold;                                          // the hand on the phone: turn, swing, roll; along the long side, away, along the short side; elbow; fingers
};
static const Way HERS = {{-44, -180, -9}, {0.064f, -0.040f, -0.068f},
    {{-1, -1, -3}, {0.010f, -0.002f, 0.013f}, -23, {{-3, -3, -3}, {-5, -5, -5}, {-5, -5, -5}, {-5, -5, -5}, {-5, -5, -5}}, {0, 0, 0, 0, 0}}};
static const Way HIS = {{-50, -166, -11}, {0.077f, -0.054f, -0.068f},
    {{0, 0, 0}, {0.001f, 0, 0.022f}, 0, {{1, 1, 1}, {0, 0, 0}, {0, 0, 0}, {0, 0, 0}, {0, 0, 0}}, {0, 0, 0, 0, 0}}};
static const uint64_t HIM = 0xFBF1DAE41545B75D;         // his model; everybody else holds it as she does
// What he wears over his shirt, by the kind of garment: its sleeve comes and goes over the phone while the arm is laid, so it isn't drawn meanwhile.
static const uint32_t OVER_SHIRT[] = {0x485EE834, 0x70D4BE6A, 0xB82D0DBA, 0x690FFEE0};

static const uint32_t PHONE_KIND = 0xB0220D24;        // the class of the phone's item interactions
static const uint32_t PHONE_LOCK = 0xAAD44E0, IMAGE_AT_LEAST = 0xAB73000;
// The game's own functions: checked against their first bytes before anything is used.
enum { LOCK, UNLOCK, PED_OF, FILL, SWAP, TASK_OF, IS_PHONE, HELD_BY, MODEL_OF, SKELETON_OF, PLAYER_PED_ID, DOES_ENTITY_EXIST, SET_POSE, PHONE_MODEL, KNOWN };
static const struct { uint32_t rva; uint8_t first[16]; } G[KNOWN] = {
    {0x4B40, {0x41,0x57,0x41,0x56,0x56,0x57,0x55,0x53,0x48,0x83,0xEC,0x28,0x8B,0x69,0x1C,0x48}},
    {0x4D9DAB0, {0x48,0x8B,0x01,0xFF,0x49,0x10,0x75,0x2A,0x49,0xB8,0x00,0x00,0x00,0x00,0xFF,0xFF}},
    {0x526E340, {0x56,0x48,0x83,0xEC,0x20,0xE8,0x86,0x8F,0x1C,0xFB,0x48,0x85,0xC0,0x74,0x1E,0x48}},
    {0xD92EB0, {0x56,0x57,0x53,0x48,0x83,0xEC,0x20,0x44,0x89,0xC6,0x89,0xD7,0x48,0x89,0xCB,0xE8}},
    {0x18D9B60, {0x41,0x57,0x41,0x56,0x41,0x54,0x56,0x57,0x55,0x53,0x48,0x83,0xEC,0x20,0x48,0x8B}},
    {0x4F3E9A0, {0x56,0x57,0x55,0x53,0x48,0x83,0xEC,0x28,0x44,0x89,0xC7,0x89,0xD3,0x89,0xCD,0xE8}},
    {0x52FEC40, {0x56,0x53,0x48,0x83,0xEC,0x28,0x48,0x85,0xD2,0x74,0x1E,0x89,0xCE,0x48,0x89,0xD1}},
    {0x4DE6250, {0xB8,0x11,0x05,0x00,0x00,0x48,0x8D,0x15,0x54,0x91,0xDD,0x05,0xC4,0xE2,0x78,0xF7}},
    {0x4E929D0, {0x81,0xE1,0xFF,0xFF,0x3F,0x00,0x81,0xF9,0xFF,0xFF,0x3F,0x00,0x74,0x3B,0x48,0x8B}},
    {0x4E258A0, {0x56,0x48,0x83,0xEC,0x20,0x48,0x89,0xCE,0xE8,0x43,0x00,0x00,0x00,0x48,0x85,0xC0}},
    {0x4504480, {0x56,0x57,0x53,0x48,0x83,0xEC,0x30,0x83,0x79,0x10,0x00,0x48,0x89,0xCE,0x78,0x37}},
    {0x3C07510, {0x56,0x57,0x48,0x83,0xEC,0x38,0x83,0x79,0x10,0x00,0x48,0x89,0xCE,0x78,0x3C,0x48}},
    {0x4C16E80, {0x56,0x48,0x83,0xEC,0x30,0x83,0x79,0x10,0x00,0x48,0x89,0xCE,0x78,0x51,0x48,0x8D}},
    {0x4C18300, {0x56,0x48,0x83,0xEC,0x30,0x83,0x79,0x10,0x00,0x48,0x89,0xCE,0x78,0x53,0x48,0x8D}},
};
// The moments the arm is laid anew at, right after these have done their work: one puts what is held in its place, one is a step of making up
// somebody's bones. `length`: whole instructions, of which none counts on its place.
static const struct { uint32_t rva; int length; uint8_t first[16]; } WATCH[] = {
    {0x4FAA510, 5, {0x41,0x56,0x56,0x57,0x53,0x48,0x81,0xEC,0x88,0x00,0x00,0x00,0x48,0x89,0xCE,0x89}},
    {0x2B98300, 10, {0x56,0x57,0x53,0x48,0x81,0xEC,0x00,0x01,0x00,0x00,0x80,0xFA,0x11,0x0F,0x87,0xEA}},
};
enum { MOMENTS = sizeof WATCH / sizeof *WATCH };

enum { OFF = 0, ON_THE_WAY = 1, IN_PLACE = 2, GIVEN_UP = -1 };
static uint8_t* base; static uint32_t image_size;
static volatile LONG checked, wanted, state, faulted, in_step;
static volatile float weight;                           // how much of the hold there is, 0 to 1
static const Way* volatile way_of = &HERS;              // of the one who is played now
static char news[8][200]; static volatile LONG news_in, news_out;
static void say(const char* text) { LONG n = news_in; if (n - news_out < 8) { strncpy_s(news[n & 7], text, _TRUNCATE); InterlockedIncrement(&news_in); } }
static void broke(const char* what) { if (!InterlockedExchange(&faulted, 1)) say(what); weight = 0; InterlockedExchange(&state, GIVEN_UP); }

template <class T> static bool rd(uintptr_t a, T* out) {
    if (a < 0x10000 || a >> 47) return false;
    SIZE_T n = 0; return ReadProcessMemory(GetCurrentProcess(), (void*)a, out, sizeof(T), &n) && n == sizeof(T);
}
static bool in_image(uintptr_t a, size_t n) { return a >= (uintptr_t)base && a + n <= (uintptr_t)base + image_size; }
template <class R, class... A> static R in(int f, A... a) { return ((R (*)(A...))(base + G[f].rva))(a...); }

// --- what a script may call -------------------------------------------------
struct alignas(32) Cells { uint64_t v[16]; };
struct Context { uint64_t* args; uint64_t* result; int32_t count, reserved; };
static void call(int f, const uint64_t* args, int n, Cells* out) {
    Cells a = {}; memset(out, 0, sizeof *out); if (n) memcpy(a.v, args, n * 8);
    Context c = {a.v, out->v, n, 0}; in<void>(f, &c);
}
static bool player(uint64_t h[2]) {
    Cells r; call(PLAYER_PED_ID, nullptr, 0, &r); h[0] = r.v[0]; h[1] = r.v[1]; if (!h[0] && !h[1]) return false;
    call(DOES_ENTITY_EXIST, h, 2, &r); return r.v[0] & 0xFF;
}

// --- the pose ----------------------------------------------------------------
static bool is_a(uintptr_t object) { uintptr_t table, f; return rd(object, &table) && in_image(table, 16) && rd(table + 8, &f) && in_image(f, 1) && ((bool (*)(uintptr_t, uint32_t))f)(object, PHONE_KIND); }
// The one the character does with the phone; hash 0: none, the phone is away or on its way.
static Pose playing(uintptr_t ped) {
    Pose p = {-1, 0}; uintptr_t task, data, now; uint32_t id, kind;
    if (!rd(ped + 0x9C, &id) || !(task = in<uintptr_t>(TASK_OF, id, 0u, (int)-1))) return p;
    if (!rd(task + 0xD0, &kind) || !rd(task + 0x1E0, &data) || !(in<uintptr_t>(IS_PHONE, kind, data, 0u) & 0xFF)) return p;
    if (!rd(task + 0x3F0, &now) || (!now && !rd(data + 0x18, &now)) || !now || !is_a(now)) return p;
    if (!rd(now + 0x290, &p.state) || !rd(now + 8, &p.hash) || p.state < 0) p = {-1, 0};
    return p;
}
// `at_once`: not by way of the animations in between.
static void change_to(const uint64_t h[2], uintptr_t ped, Pose p, bool at_once) {
    Cells r; const uint64_t a[3] = {h[0], h[1], (uint32_t)p.state}; call(SET_POSE, a, 3, &r);
    alignas(32) static uint8_t want[0x400]; memset(want, 0, sizeof want);
    void* lock = base + PHONE_LOCK; in<void>(LOCK, lock);
    __try { in<void*>(FILL, (void*)want, p.state, 3); *(uint32_t*)(want + 0x38) = p.hash; want[0x48] = 1; want[0x49] = at_once; in<uintptr_t>(SWAP, ped, (void*)want, 1u, 0u); }
    __finally { in<void>(UNLOCK, lock); }
}

// --- the phone in the hand -----------------------------------------------------
static struct { uintptr_t record; float offset[4], quat[4]; uint8_t in_use; } was;      // of the game's record: +50 where, +60 which way, +14C whether it counts
static float wrote_offset[4], wrote_quat[4]; static bool turned;
static uintptr_t record_of(uintptr_t e) { uint32_t id; return rd(e + 0x9C, &id) ? in<uintptr_t>(HELD_BY, id) : 0; }
static uint64_t model_of(uintptr_t e) { uintptr_t a, r; uint32_t id; uint64_t h = 0; if (rd(e + 0x20, &a) && rd(a + 0x5C, &id) && (r = in<uintptr_t>(MODEL_OF, id))) rd(r + 0x60, &h); return h; }
static uintptr_t find_phone(const uint64_t h[2], uintptr_t ped) {
    Cells r; call(PHONE_MODEL, h, 2, &r); const uint32_t model = (uint32_t)r.v[0]; uintptr_t mine = record_of(ped), e = 0; if (!model || !mine || !rd(mine + 0x18, &e)) return 0;
    for (int i = 0; e && i < 40; i++) {
        uintptr_t rec = record_of(e), next = 0; if (!rec || !rd(rec + 0x20, &next)) break;
        if ((uint32_t)model_of(e) == model) return rec;
        e = next;
    }
    return 0;
}
static float eased() { float w = weight; return w <= 0 ? 0 : w >= 1 ? 1 : w * w * (3 - 2 * w); }
static void between(const float a[4], const float b[4], float s, float o[4]) {       // from one direction to the other, the short way
    float c = a[0]*b[0] + a[1]*b[1] + a[2]*b[2] + a[3]*b[3], sign = c < 0 ? -1.f : 1.f, x = 1 - s, y = s; c = fabsf(c);
    if (c < 0.9995f) { float t = acosf(c), d = sinf(t); x = sinf((1 - s) * t) / d; y = sinf(s * t) / d; }
    float r[4]; for (int i = 0; i < 4; i++) r[i] = x * a[i] + y * sign * b[i]; qnorm(r); memcpy(o, r, 16);
}
static bool turn_phone(uintptr_t record) {
    float o[4], q[4]; if (!record || !rd(record + 0x50, &o) || !rd(record + 0x60, &q)) { turned = false; return false; }
    float size = q[0]*q[0] + q[1]*q[1] + q[2]*q[2] + q[3]*q[3]; if (!(size > 0.9f && size < 1.1f)) return false;
    const float s = eased(); if (s <= 0 && !turned) return true;
    // What is there now is the game's own, unless it is what was written last.
    if (!turned || was.record != record || memcmp(o, wrote_offset, 12) || memcmp(q, wrote_quat, 16)) { was.record = record; memcpy(was.offset, o, 16); memcpy(was.quat, q, 16); rd(record + 0x14C, &was.in_use); }
    memcpy(o, was.offset, 16); memcpy(q, was.quat, 16);
    if (s > 0) {
        const Way& w = *way_of; float to[4]; memcpy(to, q, 16);
        for (int i = 0; i < 3; i++) { float half = w.turn[i] * 0.00872664626f, r[4] = {0, 0, 0, cosf(half)}; r[i] = sinf(half); qmul(to, r, to); o[i] += w.move[i] * s; }
        if (s < 1) between(was.quat, to, s, q); else memcpy(q, to, 16);
    }
    memcpy(wrote_offset, o, 16); memcpy(wrote_quat, q, 16); turned = s > 0;
    memcpy((void*)(record + 0x50), o, 12); memcpy((void*)(record + 0x60), q, 16); *(uint8_t*)(record + 0x14C) = turned ? 1 : was.in_use;
    return true;
}

// --- the sleeve ----------------------------------------------------------------
// Every garment has a bit that says whether it is drawn; the game takes it away itself before it takes a garment off. Nothing is taken off here.
static uint32_t hidden[8]; static int hidden_count; static uintptr_t hidden_on; static uint32_t hidden_id;
static bool is_him(uintptr_t ped) { uintptr_t m; uint64_t h; return rd(ped + 0x20, &m) && rd(m + 0x60, &h) && h == HIM; }
// `draw` false: what he wears over his shirt is no longer drawn; true: what was hidden is drawn again.
static void garments(uintptr_t ped, bool draw) {
    uintptr_t body, table, f, worn, list, drawn; uint32_t n;
    if (!rd((ped & ~(uintptr_t)15) + 0x28, &body) || !rd(body, &table) || !in_image(table, 0x128) || !rd(table + 0x120, &f) || !in_image(f, 1)) return;
    worn = ((uintptr_t (*)(uintptr_t))f)(body); if (!worn || !rd(worn + 0x1C, &n) || !n || n > 128 || !rd(worn + 0x20, &list) || !rd(worn + 0x30, &drawn) || !list || !drawn) return;
    for (uint32_t i = 0; i < n; i++) {
        uint32_t name, kind; uint8_t bits; const uintptr_t at = drawn + i * 0x50ull + 0x4B;
        if (!rd(list + i * 0x110ull + 0x10, &name) || !rd(list + i * 0x110ull + 0x1C, &kind) || !rd(at, &bits)) return;
        int k = 0; while (k < hidden_count && hidden[k] != name) k++;
        if (draw) { if (k < hidden_count) *(uint8_t*)at |= 1; continue; }
        bool over = false; for (uint32_t o : OVER_SHIRT) over |= o == kind;
        if (!over || !(bits & 1)) continue;             // (one the game doesn't draw anyway is left to it)
        if (k == hidden_count) { if (k == 8) continue; hidden[hidden_count++] = name; }
        *(uint8_t*)at &= 0xFE;
    }
}
static void show_sleeve() {
    if (!hidden_count) return;
    uint32_t id; if (hidden_on && rd(hidden_on + 0x9C, &id) && id == hidden_id && is_him(hidden_on)) garments(hidden_on, true);
    hidden_count = 0; hidden_on = 0;
}
static void hide_sleeve(uintptr_t ped) {
    if (hidden_on != ped) { show_sleeve(); if (!rd(ped + 0x9C, &hidden_id)) return; hidden_on = ped; }
    garments(ped, false);
}

// --- the arm -------------------------------------------------------------------
static volatile uintptr_t players, phone_record; static volatile LONG laying, laid_once, arm_says;
static Arm the_arm; static uintptr_t arm_bones; static Bone old_bones[1024];
struct Laid { uintptr_t bones; float hand[7], elbow[3]; }; static Laid laid[4]; static int laid_next;
static void lay_arm() {
    if (!(weight > 0) || faulted) return;
    const uintptr_t ped = players, rec = phone_record; if (!ped || !rec || InterlockedExchange(&laying, 1)) return;
    __try {
        uintptr_t sk, from, data, list; uint16_t n = 0; int32_t all = 0, second = 0; int16_t prop = -1; const float s = eased(); if (s <= 0) __leave;
        if (*(uintptr_t*)(rec + 0x10) != ped || (prop = *(int16_t*)(rec + 0x148)) < 0) { arm_says = -1; __leave; }
        sk = in<uintptr_t>(SKELETON_OF, ped); if (!sk) { arm_says = -2; __leave; }
        from = *(uintptr_t*)sk; data = *(uintptr_t*)(sk + 0x18); all = *(int32_t*)(sk + 0x1D4); second = *(int32_t*)(sk + 0x1D8);
        if (!from || !data || all <= 0 || all > 4096 || second != all) { arm_says = -3; __leave; }
        n = *(uint16_t*)(data + 0x6C); list = *(uintptr_t*)(data + 0x28); if (n > all || prop >= n || !list) { arm_says = -3; __leave; }
        if (arm_bones != list || the_arm.prop != prop) {
            arm_bones = 0;
            if (!arm_of(the_arm, prop, n, [&](int i) { return (int)*(int16_t*)(list + i * 80ull + 0x46); }, [&](int i) { return *(uint32_t*)(list + i * 80ull + 0x1C); })) { arm_says = -4; __leave; }
            arm_bones = list;
        }
        const int16_t* where = (const int16_t*)(from + 0x30 + (uint64_t)second * 96); Bone* bones = (Bone*)(from + 0x30 + (uint64_t)second * 48); static Bone spare;
        auto at = [&](int i) -> Bone* { int k = where[i]; return k >= 0 && k < all ? bones + k : &spare; };
        Laid* last = nullptr; for (auto& l : laid) if (l.bones == from) last = &l;
        const Bone *hand = at(the_arm.hand), *fore = at(the_arm.fore);
        if (last && !memcmp(last->hand, hand->q, 16) && !memcmp(last->hand + 4, hand->p, 12) && !memcmp(last->elbow, fore->p, 12)) __leave;      // still as it was laid
        float offset[3], way[4]; memcpy(offset, (void*)(rec + 0x50), 12); memcpy(way, (void*)(rec + 0x60), 16);
        if (s < 1) for (int i = 0; i < the_arm.count; i++) if (the_arm.kind[i]) old_bones[i] = *at(i);
        if (bend(the_arm, at, offset, way, way_of->hold) < 0) { arm_says = -5; __leave; }
        if (s < 1) for (int i = 0; i < the_arm.count; i++) if (the_arm.kind[i]) { Bone* b = at(i); between(old_bones[i].q, b->q, s, b->q); for (int k = 0; k < 3; k++) b->p[k] = old_bones[i].p[k] + (b->p[k] - old_bones[i].p[k]) * s; }
        if (!last) { last = &laid[laid_next]; laid_next = (laid_next + 1) & 3; }
        last->bones = from; memcpy(last->hand, hand->q, 16); memcpy(last->hand + 4, hand->p, 12); memcpy(last->elbow, fore->p, 12);
        arm_says = 1; laid_once = 1;
    } __except (EXCEPTION_EXECUTE_HANDLER) { broke("the arm can't be laid; the sideways hold is off until VOID is started again"); }
    InterlockedExchange(&laying, 0);
}
// (More than the watched ones have, so that whatever they are given goes on to them.)
typedef uintptr_t (*Any)(uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t);
static Any after[MOMENTS];
template <int K> static uintptr_t watched(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d, uintptr_t e, uintptr_t f, uintptr_t g, uintptr_t h, uintptr_t i, uintptr_t j) { uintptr_t r = after[K](a, b, c, d, e, f, g, h, i, j); lay_arm(); return r; }
static const Any OURS[MOMENTS] = {watched<0>, watched<1>};

static bool runs(uintptr_t a) { MEMORY_BASIC_INFORMATION i; return a > 0x10000 && VirtualQuery((void*)a, &i, sizeof i) && i.State == MEM_COMMIT && !(i.Protect & PAGE_GUARD) && (i.Protect & 0xF0); }
static void jump(uint8_t* at, uintptr_t to) { const uint8_t j[6] = {0xFF, 0x25, 0, 0, 0, 0}; memcpy(at, j, 6); memcpy(at + 6, &to, 8); }
// Everything is made ready beside the program; the place itself is changed in a single write.
static bool watch(int k) {
    uint8_t* at = base + WATCH[k].rva; const int length = WATCH[k].length; if ((uintptr_t)at & 7) return false;
    const bool others = at[0] == 0xE9; uintptr_t next = 0; if (others) { int32_t far_; memcpy(&far_, at + 1, 4); next = (uintptr_t)at + 5 + far_; }      // a mod came first: ours goes before it
    if (others ? !runs(next) : memcmp(at, WATCH[k].first, 16) != 0) return false;
    uint8_t* room = nullptr; for (uintptr_t a = ((uintptr_t)base + image_size + 0xFFFF) & ~0xFFFFull; !room && a - (uintptr_t)at < 0x7F000000; a += 0x10000) room = (uint8_t*)VirtualAlloc((void*)a, 4096, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    if (!room) return false;
    if (!others) { memcpy(room, at, length); jump(room + length, (uintptr_t)at + length); }
    jump(room + 64, (uintptr_t)OURS[k]);
    DWORD old; if (!VirtualProtect(room, 4096, PAGE_EXECUTE_READ, &old)) return false;
    FlushInstructionCache(GetCurrentProcess(), room, 128); after[k] = others ? (Any)next : (Any)room;
    uint8_t now[8]; memcpy(now, at, 8); int32_t far_ = (int32_t)(room + 64 - (at + 5)); now[0] = 0xE9; memcpy(now + 1, &far_, 4); LONG64 word; memcpy(&word, now, 8);
    if (!VirtualProtect(at, 16, PAGE_EXECUTE_READWRITE, &old)) return false;
    InterlockedExchange64((volatile LONG64*)at, word); DWORD ours; VirtualProtect(at, 16, old, &ours); FlushInstructionCache(GetCurrentProcess(), at, 16); return true;
}

// --- one step, on the game's script thread ------------------------------------
static volatile LONG64 wanted_at, held_at;              // when the hold was asked for, and when it was there last
static uint64_t looked, applied, stepped, away; static LONG had; static int tries; static Pose before, now_playing;
static bool asked, told;                                // the game was asked for the pose; the log knows how it went
static const uint64_t PATIENCE = 3500;                  // so long it may take before the program is shown elsewhere
static void step() {
    const uint64_t now = GetTickCount64(); const float passed = stepped && now - stepped < 100 ? (now - stepped) * 0.001f : 0.015f; stepped = now;
    const LONG want = wanted; const bool all = want != had || now - looked >= 100;
    if (want != had) { had = want; tries = 0; told = false; laid_once = arm_says = 0; }
    uint64_t h[2]; uintptr_t ped = 0; if (player(h)) { alignas(16) uint64_t c[2] = {h[0], h[1]}; ped = in<uintptr_t>(PED_OF, (void*)c); }
    if (!ped) { show_sleeve(); weight = 0; players = phone_record = 0; turned = asked = false; now_playing = {0, 0}; return; }
    if (players != ped) { show_sleeve(); weight = 0; phone_record = 0; turned = asked = false; players = ped; }
    way_of = is_him(ped) ? &HIS : &HERS;
    if (all) { looked = now; now_playing = playing(ped); }
    if (now_playing.hash) away = 0; else if (!away) away = now; else if (now - away > 1000) asked = false;
    const bool there = now_playing.hash == SIDEWAYS.hash;
    if (there) tries = 0;
    else if (want && all && now_playing.hash && (!asked || (now - applied > 1500 && tries < 4))) {
        if (asked) tries++; else { before = now_playing; asked = true; }
        change_to(h, ped, SIDEWAYS, tries > 1); applied = now; now_playing = playing(ped);
    }
    float w = weight; if (want && there) { w += passed / 0.35f; if (w > 1) w = 1; } else { w -= passed / 0.25f; if (w < 0) w = 0; }
    const uintptr_t record = w > 0 || turned ? find_phone(h, ped) : 0; const bool has = record != 0; if (!has) w = 0;
    phone_record = record; weight = w; if (has) turn_phone(record); else turned = false;
    if (w > 0 && way_of == &HIS) hide_sleeve(ped); else show_sleeve();
    if (!want && asked && w <= 0 && now_playing.hash) { asked = false; change_to(h, ped, before, false); now_playing = playing(ped); }
    if (w > 0) held_at = (LONG64)now;
    InterlockedExchange(&state, w > 0 ? IN_PLACE : want ? ON_THE_WAY : OFF);
    if (want && !told) {
        if (w >= 1 && (laid_once || arm_says < 0)) { told = true; char t[200]; if (laid_once) say("the phone is held sideways"); else { sprintf_s(t, "the phone is sideways, but the arm stays as it is (%ld)", arm_says); say(t); } }
        else if (now - (uint64_t)wanted_at > PATIENCE) { told = true; char t[200]; sprintf_s(t, "the phone can't be held sideways here: pose %d (%08X), asked %d times, phone %s", now_playing.state, now_playing.hash, (int)asked + tries, has ? "found" : "not found"); say(t); }
    }
}

// --- for the engine -------------------------------------------------------------
extern "C" {
// Before anybody changes the program: whether it is the one the hold was made for.
int void_hold_verify(uintptr_t image) {
    base = (uint8_t*)image; const IMAGE_NT_HEADERS64* nt = (const IMAGE_NT_HEADERS64*)(base + ((const IMAGE_DOS_HEADER*)base)->e_lfanew); image_size = nt->OptionalHeader.SizeOfImage;
    if (image_size < IMAGE_AT_LEAST) return 0;
    for (auto& g : G) if (memcmp(base + g.rva, g.first, 16)) return 0;
    checked = 1; return 1;
}
// ... and after that, before the game runs. Gives at how many of the two moments the arm can be laid.
int void_hold_install() { if (checked != 1) return -1; int n = 0; for (int k = 0; k < MOMENTS; k++) n += watch(k); checked = 2; return n; }
// A program is shown sideways (or no longer): asked in every frame.
void void_hold_want(int on) { on = on != 0; if (wanted != on) { if (on) wanted_at = held_at = (LONG64)GetTickCount64(); InterlockedExchange(&wanted, on); } }
// Whether a step is due.
int void_hold_due() { return checked == 2 && (faulted ? hidden_count > 0 : wanted || had || weight > 0 || turned || asked || hidden_count) && GetTickCount64() - stepped >= 5; }
void void_hold_step() {
    if (InterlockedExchange(&in_step, 1)) return;
    if (faulted) {                                      // no more of it, but he gets his sleeve back
        __try { show_sleeve(); } __except (EXCEPTION_EXECUTE_HANDLER) { hidden_count = 0; }
        InterlockedExchange(&in_step, 0); return;
    }
    __try { step(); } __except (EXCEPTION_EXECUTE_HANDLER) { broke("the game refused a step; the sideways hold is off until VOID is started again"); }
    InterlockedExchange(&in_step, 0);
}
// 0: not asked for. 1: on the way. 2: the phone is held sideways. -1: it is not, and won't be for now.
int void_hold_state() {
    if (checked != 2 || faulted) return GIVEN_UP;
    if (state == IN_PLACE || !wanted) return state;
    return (int64_t)(GetTickCount64() - (uint64_t)held_at) > (int64_t)PATIENCE ? GIVEN_UP : ON_THE_WAY;
}
// The next line for the log, if there is one. For one thread.
int void_hold_news(char* out, int room) { if (news_out == news_in || room < 1) return 0; strncpy_s(out, room, news[news_out & 7], _TRUNCATE); InterlockedIncrement(&news_out); return (int)strlen(out); }
}
