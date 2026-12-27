//@ common
// The hologram of hologram.rs, drawn by a graphics chip. The settings page and the phone app both use this file.
// Light is added up as 1 - exp(-light), which is what blending "1 - (1 - a)(1 - b)" does.
precision highp float;
uniform vec2 u_size, u_centre; // in pixels, y up
uniform float u_radius, u_dense, u_time, u_level, u_bright, u_gather;
uniform float u_angle, u_flow;
uniform vec2 u_turn;  // turned by hand: around, and over
uniform float u_wake; // 0: a point of light, 1: all of it
uniform float u_wave; // how far a ring of light has travelled out from the core
const float TAU = 6.2831853;

//@ space
float thin() { return clamp(u_radius / u_dense / 110.0, 0.55, 1.5) * u_dense; }
float ease(float t) { return 1.0 - pow(1.0 - clamp(t, 0.0, 1.0), 3.0); }
/// The inner shells wake first.
float born(float far, float phase) { return ease((u_wake - 0.02 - 0.42 * far - 0.18 * phase) / 0.38); }
float passing(float far) { float d = (far - u_wave) / 0.13; return 1.5 * exp(-d * d); }
vec3 turned(vec3 p, float around, float over) {
    float s = sin(around), c = cos(around), v = sin(over), w = cos(over);
    vec3 q = vec3(p.x * c + p.z * s, p.y, p.z * c - p.x * s);
    return vec3(q.x, q.y * w - q.z * v, q.y * v + q.z * w);
}
vec4 onto(vec2 pixel) { return vec4(pixel / u_size * 2.0 - 1.0, 0.0, 1.0); }

//@ line.vert
attribute vec3 a_from, a_to;
attribute vec4 a_trace; // shell radius, shell spin, phase, 0 for a trace, 1 for a bracket, 2 for a streak
attribute vec4 a_place; // end (0 or 1), side (-1 or 1), step, steps
varying vec3 v_at; // across, along, and the length, in widths
varying float v_power;

vec3 spot(vec3 p, float size) {
    vec3 q = turned(p, u_angle * a_trace.y + u_turn.x, 0.38 + 0.08 * sin(u_time * 0.4) + u_turn.y);
    float near = 1.0 / (1.0 - 0.22 * q.z * size);
    return vec3(u_centre + q.xy * size * u_radius * near, q.z);
}

void main() {
    float phase = a_trace.z, end = a_place.x, width = thin(), power;
    vec3 a, b;
    if (a_trace.w > 1.5) {
        // Data rushing in from beyond the screen as it wakes. a_from: direction, and how far off it begins.
        float gone = clamp((u_wake * 1.7 - 0.6 * phase) / 0.42, 0.0, 1.0), tail = max(0.0, gone - 0.1);
        vec2 way = vec2(cos(a_from.x + gone * gone * 0.7), sin(a_from.x + gone * gone * 0.7));
        a = vec3(u_centre + way * u_radius * mix(a_from.z, 0.1, gone * gone), 1.0);
        b = vec3(u_centre + way * u_radius * mix(a_from.z, 0.1, tail * tail), 1.0);
        power = 1.3 * sin(gone * TAU * 0.5) * mix(1.0, 0.1, end) * u_bright;
        width *= 0.8 + 0.8 * phase;
    } else if (a_trace.w > 0.5) {
        // Broken arcs that turn around the sphere, facing the viewer. a_from, a_to: angle, inset, reach.
        float grown = ease((u_wake - 0.66) / 0.34), turn = u_angle * a_trace.y;
        float r = (a_from.z + u_level * 0.06 - u_gather * 0.15) * u_radius * mix(0.8, 1.0, grown);
        float one = a_trace.x + (a_from.x - a_trace.x) * grown + turn, two = a_trace.x + (a_to.x - a_trace.x) * grown + turn;
        a = vec3(u_centre + vec2(cos(one), sin(one)) * (r - a_from.y * u_radius), 1.0);
        b = vec3(u_centre + vec2(cos(two), sin(two)) * (r - a_to.y * u_radius), 1.0);
        power = (0.5 + passing(1.2)) * u_bright * grown;
    } else {
        if (phase < 0.2) width *= 1.7;
        float grown = born(a_trace.x, phase);
        float push = u_level * 0.24 * (0.5 + 0.5 * sin(u_time * 11.0 + phase * TAU));
        float size = (a_trace.x * (1.0 - u_gather * (1.0 - 0.4 * phase)) + push) * mix(0.3, 1.0, grown);
        // While waking, each trace writes itself from its first point to its last.
        float written = clamp(grown * a_place.w - a_place.z, 0.0, 1.0);
        a = spot(a_from, size);
        b = spot(mix(a_from, a_to, written), size);
        float front = clamp(mix(a.z, b.z, end) * 0.5 + 0.5, 0.0, 1.0);
        float behind = mod(u_flow + phase * 2.4, 2.4) * a_place.w - a_place.z - end;
        float lit = behind >= 0.0 && behind < 3.0 ? 1.6 * (1.0 - behind / 3.0) : 0.0;
        lit += passing(length(a_from) * a_trace.x) + (1.0 - grown) * 2.0;
        power = ((0.10 + 0.75 * front * front) * (1.0 + u_level) + lit * (0.25 + front)) * u_bright * step(0.001, written);
    }
    vec2 along = b.xy - a.xy;
    float far = length(along), reach = width * 3.0 + 1.0;
    along = far > 0.0 ? along / far : vec2(1.0, 0.0);
    float past = end * far + (end * 2.0 - 1.0) * reach;
    v_at = vec3(a_place.y * reach, past, far) / width;
    v_power = power;
    gl_Position = onto(a.xy + along * past + vec2(-along.y, along.x) * a_place.y * reach);
}

//@ line.frag
varying vec3 v_at; // across, along, and the length, in widths
varying float v_power;
/// How much of a soft line lies between its ends. Where one step stops the next begins, and the two add up to one.
float within(float soft) { return smoothstep(-soft, soft, v_at.y) - smoothstep(-soft, soft, v_at.y - v_at.z); }
void main() {
    float d = v_at.x * v_at.x;
    gl_FragColor = vec4(1.0 - exp(-v_power * (exp(-d * 1.8) * within(1.3) + 0.10 * exp(-d * 0.35) * within(3.0))));
}

//@ point.vert
attribute vec3 a_from;
attribute vec4 a_trace; // as above, 1 for a mote
varying float v_power;
void main() {
    float phase = a_trace.z, size, width = thin();
    vec3 q;
    if (a_trace.w > 0.5) {
        q = turned(a_from, u_angle * 0.6 + u_turn.x, u_turn.y);
        float far = length(a_from), grown = born(far, 0.5);
        size = (1.0 - u_gather + u_level * 0.25) * mix(0.2, 1.0, grown);
        v_power = (0.3 + 0.35 * q.z + passing(far) * 0.5) * (0.5 + 0.5 * sin(u_time * 1.7 + phase)) * grown;
        width *= 1.1;
    } else {
        float grown = born(a_trace.x, phase);
        float push = u_level * 0.24 * (0.5 + 0.5 * sin(u_time * 11.0 + phase * TAU));
        size = (a_trace.x * (1.0 - u_gather * (1.0 - 0.4 * phase)) + push) * mix(0.3, 1.0, grown);
        q = turned(a_from, u_angle * a_trace.y + u_turn.x, 0.38 + 0.08 * sin(u_time * 0.4) + u_turn.y);
        size /= 1.0 - 0.22 * q.z * size;
        v_power = (0.65 + 0.5 * q.z + passing(a_trace.x)) * step(0.98, grown);
        width *= phase < 0.2 ? 3.74 : 2.2;
    }
    v_power = max(v_power, 0.0) * u_bright;
    gl_Position = onto(u_centre + q.xy * size * u_radius);
    gl_PointSize = width * 4.4;
}

//@ point.frag
varying float v_power;
void main() {
    vec2 d = (gl_PointCoord - 0.5) * 4.4;
    float d2 = dot(d, d);
    gl_FragColor = vec4(1.0 - exp(-v_power * exp(-d2 * 1.4) * max(0.0, 1.0 - sqrt(d2) / 2.2)));
}

//@ colour.vert
attribute vec3 a_from;
void main() { gl_Position = vec4(a_from.xy, 0.0, 1.0); }

//@ colour.frag
uniform sampler2D u_light;
// Colours of faint and of bright light; a new one spreads from the core with the wave.
uniform vec3 u_faint, u_vivid, u_faint_old, u_vivid_old;
float glow(float far, float size) {
    float d = far / size;
    return exp(-d * d * 1.4) * max(0.0, 1.0 - d / 2.2);
}
void main() {
    float far = distance(gl_FragCoord.xy, u_centre) / u_radius;
    float beat = 1.0 + 0.08 * sin(u_time * 2.2) + u_level * 0.9;
    float lit = smoothstep(0.02, 0.2, u_wake), flash = lit * (1.0 - smoothstep(0.16, 0.5, u_wake));
    // It begins as the white spark of the phone's splash screen.
    float core = mix(2.5, 1.5 * u_bright, lit) * glow(far, mix(0.035, 0.13 * beat, lit)) + (0.42 * lit + 0.3 * flash) * u_bright * glow(far, 0.42 * beat);
    float t = 1.0 - (1.0 - texture2D(u_light, gl_FragCoord.xy / u_size).r) * exp(-core);
    float reached = 1.0 - smoothstep(u_wave - 0.12, u_wave + 0.12, far);
    vec3 faint = mix(u_faint_old, u_faint, reached), vivid = mix(u_vivid_old, u_vivid, reached);
    vec3 colour = t * mix(vec3(1.0), faint + (vivid - faint) * t, lit);
    // A little noise, so that the soft glow shows no bands.
    colour += (fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5) / 255.0 * step(0.004, t);
    gl_FragColor = vec4(colour, max(t, max(colour.r, max(colour.g, colour.b))));
}
