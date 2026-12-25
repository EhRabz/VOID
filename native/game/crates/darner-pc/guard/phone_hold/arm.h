// Her right hand and arm: puts the hand on the phone where it is wanted and lets elbow and shoulder follow. Only numbers in here, nothing of the game.
#pragma once
#include <stdint.h>
#include <math.h>
#include <string.h>
struct Bone { float q[4], p[4], s[4]; };                 // as the game keeps them: which way, where, how big; seen from the character
struct Hold { float turn[3], move[3], elbow, finger[5][3], spread[5]; };          // degrees and metres, as seen on the sideways phone; fingers: how far each joint is opened
struct Helper { uint32_t name; float q[4], p[3]; };
struct Finger { uint32_t name; float q[4], p[3]; int finger, level; };
#include "armref.h"
typedef float V3[3]; typedef float Q4[4];
static void qmul(const float a[4], const float b[4], float o[4]) {
    float r[4] = {a[3]*b[0]+a[0]*b[3]+a[1]*b[2]-a[2]*b[1], a[3]*b[1]-a[0]*b[2]+a[1]*b[3]+a[2]*b[0], a[3]*b[2]+a[0]*b[1]-a[1]*b[0]+a[2]*b[3], a[3]*b[3]-a[0]*b[0]-a[1]*b[1]-a[2]*b[2]}; memcpy(o, r, 16);
}
static void qconj(const float a[4], float o[4]) { o[0] = -a[0]; o[1] = -a[1]; o[2] = -a[2]; o[3] = a[3]; }
static void qnorm(float a[4]) { float l = sqrtf(a[0]*a[0]+a[1]*a[1]+a[2]*a[2]+a[3]*a[3]); if (l > 0) for (int i = 0; i < 4; i++) a[i] /= l; }
static void cross(const float a[3], const float b[3], float o[3]) { float r[3] = {a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]}; memcpy(o, r, 12); }
static float dot3(const float a[3], const float b[3]) { return a[0]*b[0]+a[1]*b[1]+a[2]*b[2]; }
static float unit(float a[3]) { float l = sqrtf(dot3(a, a)); if (l > 1e-9f) for (int i = 0; i < 3; i++) a[i] /= l; return l; }
static void qrot(const float q[4], const float v[3], float o[3]) { float t[3], u[3]; cross(q, v, t); for (int i = 0; i < 3; i++) t[i] *= 2; cross(q, t, u); for (int i = 0; i < 3; i++) u[i] += v[i] + q[3] * t[i]; memcpy(o, u, 12); }
static void qaxis(const float a[3], float angle, float o[4]) { float s = sinf(angle / 2); o[0] = a[0]*s; o[1] = a[1]*s; o[2] = a[2]*s; o[3] = cosf(angle / 2); }
// The direction whose x lies along `x` and whose z is as near to `z` as it can be.
static void frame(const float x_[3], const float z_[3], float q[4]) {
    float x[3], y[3], z[3]; memcpy(x, x_, 12); unit(x); cross(z_, x, y); unit(y); cross(x, y, z);
    float m00 = x[0], m10 = x[1], m20 = x[2], m01 = y[0], m11 = y[1], m21 = y[2], m02 = z[0], m12 = z[1], m22 = z[2], t = m00 + m11 + m22;
    if (t > 0) { float s = sqrtf(t + 1) * 2; q[3] = s / 4; q[0] = (m21 - m12) / s; q[1] = (m02 - m20) / s; q[2] = (m10 - m01) / s; }
    else if (m00 > m11 && m00 > m22) { float s = sqrtf(1 + m00 - m11 - m22) * 2; q[3] = (m21 - m12) / s; q[0] = s / 4; q[1] = (m01 + m10) / s; q[2] = (m02 + m20) / s; }
    else if (m11 > m22) { float s = sqrtf(1 + m11 - m00 - m22) * 2; q[3] = (m02 - m20) / s; q[0] = (m01 + m10) / s; q[1] = s / 4; q[2] = (m12 + m21) / s; }
    else { float s = sqrtf(1 + m22 - m00 - m11) * 2; q[3] = (m10 - m01) / s; q[0] = (m02 + m20) / s; q[1] = (m12 + m21) / s; q[2] = s / 4; }
    qnorm(q);
}
enum { NOT_ARM = 0, UPPER = 1, FORE = 2, HAND = 3 };
struct Arm { int upper, fore, hand, prop, count, knuckle; uint8_t kind[1024]; int16_t helper[1024]; };
// Which bones go with which part. `parent` and `name` of bone i.
template <class P, class N> static bool arm_of(Arm& a, int prop, int count, P parent, N name) {
    if (count < 8 || count > 1024 || prop < 0 || prop >= count) return false;
    a.prop = prop; a.count = count; a.knuckle = 0; a.hand = parent(prop); if (a.hand <= 0 || a.hand >= count) return false;
    a.fore = parent(a.hand); if (a.fore <= 0 || a.fore >= count) return false;
    a.upper = parent(a.fore); if (a.upper <= 0 || a.upper >= count) return false;
    for (int i = 0; i < count; i++) {
        int j = i, k = NOT_ARM; for (int n = 0; j > 0 && j < count && n < 64; n++, j = parent(j)) if (j == a.hand) { k = HAND; break; } else if (j == a.fore) { k = FORE; break; } else if (j == a.upper) { k = UPPER; break; }
        a.kind[i] = (uint8_t)(i == prop ? NOT_ARM : k); a.helper[i] = -1;
        if (k == HAND && i != a.hand && i != prop) for (int h = 0; h < (int)(sizeof FINGERS / sizeof *FINGERS); h++) if (FINGERS[h].name == name(i)) { a.helper[i] = (int16_t)h; if (FINGERS[h].name == 0xF60D682C) a.knuckle = i; }
        if (k == FORE) for (int h = 0; h < (int)(sizeof HELPERS / sizeof *HELPERS); h++) if (HELPERS[h].name == name(i)) a.helper[i] = (int16_t)h;
    }
    return true;
}
// `at(i)` gives bone i. The phone hangs on the bone `prop` at `offset`, `way`; that bone is left alone, so the phone stays where it is.
// Gives how far the hand is out of reach, in metres, or -1: nothing done.
template <class B> static float bend(const Arm& a, B at, const float offset[3], const float way[4], const Hold& h) {
    Q4 qp, qh, qt = {0, 0, 0, 1}; V3 pp, ph, t; const Bone prop = *at(a.prop); qmul(prop.q, way, qp); qnorm(qp); qrot(prop.q, offset, pp); for (int i = 0; i < 3; i++) pp[i] += prop.p[i];
    for (int i = 0; i < 3; i++) { V3 x = {}; x[i] = 1; Q4 r; qaxis(x, h.turn[i] * 0.01745329252f, r); qmul(r, qt, qt); }
    qmul(qt, GRIP_WAY, qh); for (int i = 0; i < 3; i++) t[i] = GRIP_AT[i] - PALM[i]; qrot(qt, t, ph); for (int i = 0; i < 3; i++) ph[i] += PALM[i] + h.move[i];
    Q4 hand; V3 T; qmul(qp, qh, hand); qnorm(hand); qrot(qp, ph, T); for (int i = 0; i < 3; i++) T[i] += pp[i];
    V3 S, E, W, u, a1, b1; memcpy(S, at(a.upper)->p, 12); memcpy(E, at(a.fore)->p, 12); memcpy(W, at(a.hand)->p, 12); const Bone old_hand = *at(a.hand);
    for (int i = 0; i < 3; i++) { a1[i] = E[i] - S[i]; b1[i] = W[i] - E[i]; u[i] = T[i] - S[i]; }
    float la = sqrtf(dot3(a1, a1)), lb = sqrtf(dot3(b1, b1)), l = unit(u), most = (la + lb) * 0.998f, least = fabsf(la - lb) * 1.05f + 0.01f, out = 0;
    if (!(la > 0.05f && la < 1 && lb > 0.05f && lb < 1 && l > 1e-4f && l < 5)) return -1;
    if (l > most || l < least) { float now = l > most ? most : least; out = fabsf(l - now); l = now; for (int i = 0; i < 3; i++) T[i] = S[i] + u[i] * l; }
    V3 pole, E2, a2, b2, n1, n2; float along = dot3(ELBOW, u); for (int i = 0; i < 3; i++) pole[i] = ELBOW[i] - u[i] * along; if (unit(pole) < 1e-4f) return -1;
    Q4 sw; qaxis(u, h.elbow * 0.01745329252f, sw); qrot(sw, pole, pole);
    float x = (la * la - lb * lb + l * l) / (2 * l), hh = la * la - x * x, y = hh > 0 ? sqrtf(hh) : 0; for (int i = 0; i < 3; i++) E2[i] = S[i] + u[i] * x + pole[i] * y;
    for (int i = 0; i < 3; i++) { a2[i] = E2[i] - S[i]; b2[i] = T[i] - E2[i]; }
    cross(a1, b1, n1); if (unit(n1) < 1e-6f) return -1; cross(a2, b2, n2); if (unit(n2) < 1e-6f) return -1;
    Q4 ua, ub, fa, fb, du, df, dh, c, want, turn; frame(a1, n1, ua); frame(a2, n2, ub); frame(b1, n1, fa); frame(b2, n2, fb);
    qconj(ua, c); qmul(ub, c, du); qconj(fa, c); qmul(fb, c, df); qconj(old_hand.q, c); qmul(hand, c, dh);
    // How much further the hand is turned over than in the usual hold; the bones along the forearm take their share.
    V3 f; memcpy(f, b2, 12); unit(f); qmul(fb, HAND_ON_FORE, want); qconj(want, c); qmul(hand, c, turn); float over = 2 * atan2f(dot3(turn, f), turn[3]); if (over > 3.14159265f) over -= 6.2831853f; if (over < -3.14159265f) over += 6.2831853f;
    // A hand of another size has the same hold, with fingers as long as its own.
    float big = 1; if (a.knuckle > 0) { const Finger& r = FINGERS[a.helper[a.knuckle]]; V3 k; for (int i = 0; i < 3; i++) k[i] = at(a.knuckle)->p[i] - W[i]; big = sqrtf(dot3(k, k) / dot3(r.p, r.p)); if (!(big > 0.6f && big < 1.7f) || fabsf(big - 1) < 0.03f) big = 1; }
    for (int i = 0; i < a.count; i++) {
        if (!a.kind[i]) continue; Bone* b = at(i); V3 v, w; Q4 q; const float *from = a.kind[i] == HAND ? W : a.kind[i] == FORE ? E : S, *to = a.kind[i] == HAND ? T : a.kind[i] == FORE ? E2 : S, *d = a.kind[i] == HAND ? dh : a.kind[i] == FORE ? df : du;
        if (a.kind[i] == HAND && a.helper[i] >= 0) {      // the fingers as in the usual hold, every joint opened as asked, the last one first
            const Finger& r = FINGERS[a.helper[i]]; memcpy(v, r.p, 12); memcpy(q, r.q, 16);
            for (int j = r.level - 1; j >= 0; j--) {
                Q4 o, s; qaxis(HINGE[r.finger], h.finger[r.finger][j] * 0.01745329252f, o); if (!j) { qaxis(SIDE[r.finger], h.spread[r.finger] * 0.01745329252f, s); qmul(s, o, o); }
                const float* at_ = JOINT[r.finger][j]; V3 z; for (int k = 0; k < 3; k++) z[k] = v[k] - at_[k]; qrot(o, z, z); for (int k = 0; k < 3; k++) v[k] = at_[k] + z[k]; qmul(o, q, q);
            }
            for (int k = 0; k < 3; k++) v[k] *= big;
            qrot(hand, v, w); qmul(hand, q, q);
        } else if (a.kind[i] == FORE && a.helper[i] >= 0) { const Helper& r = HELPERS[a.helper[i]]; for (int k = 0; k < 3; k++) v[k] = r.p[k] * lb / FORE_LONG; qrot(fb, v, w); qmul(fb, r.q, q); }
        else { for (int k = 0; k < 3; k++) v[k] = b->p[k] - from[k]; qrot(d, v, w); qmul(d, b->q, q); }
        if (a.kind[i] == FORE) { float share = dot3(w, f) / lb; share = share < 0 ? 0 : share > 1 ? 1 : share; Q4 r; qaxis(f, over * share, r); qrot(r, w, w); qmul(r, q, q); }
        qnorm(q); memcpy(b->q, q, 16); for (int k = 0; k < 3; k++) b->p[k] = to[k] + w[k];
    }
    return out;
}
