import * as shaders from "./shaders.js";
import { add, cross, halton, inverse, lens, scale, sub, times, unit, view } from "./maths.js";

export const WIDTH = 1920;
export const HEIGHT = 1080;
const FLIP = [1, 0, 0, 0, 0, -1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];

export const linear = (hex, alpha = 1) => {
  const parts = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255);
  return [...parts.map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)), alpha];
};

export class Stage {
  constructor(canvas) {
    const gl = canvas.getContext("webgl2", { alpha: false, antialias: false, preserveDrawingBuffer: true });
    if (!gl.getExtension("EXT_color_buffer_float")) throw new Error("float targets are missing");
    gl.getExtension("OES_texture_float_linear");
    this.sharp = gl.getExtension("EXT_texture_filter_anisotropic");
    this.gl = gl;
    gl.bindVertexArray(gl.createVertexArray());
    this.programs = {
      picture: this.program(shaders.QUAD, shaders.PICTURE),
      wing: this.program(shaders.QUAD, shaders.WING),
      dot: this.program(shaders.QUAD, shaders.DOT),
      line: this.program(shaders.QUAD, shaders.LINE),
      shards: this.program(shaders.SHARDS, shaders.SHARD),
      water: this.program(shaders.FULL, shaders.WATER),
      copy: this.program(shaders.FULL, shaders.COPY),
      finish: this.program(shaders.FULL, shaders.FINISH),
    };
    this.mirror = this.target(WIDTH, HEIGHT, gl.RGBA16F);
    this.scene = this.target(WIDTH, HEIGHT, gl.RGBA16F);
    this.sum = this.target(WIDTH, HEIGHT, gl.RGBA16F);
    this.pixels = new Uint8Array(WIDTH * HEIGHT * 4);
  }

  program(vertex, fragment) {
    const { gl } = this;
    const made = gl.createProgram();
    for (const [kind, text] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, text);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader));
      gl.attachShader(made, shader);
    }
    gl.linkProgram(made);
    if (!gl.getProgramParameter(made, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(made));
    const places = {};
    for (let i = 0; i < gl.getProgramParameter(made, gl.ACTIVE_UNIFORMS); i += 1) {
      const { name, type } = gl.getActiveUniform(made, i);
      places[name] = { at: gl.getUniformLocation(made, name), type };
    }
    return { made, places };
  }

  target(width, height, format) {
    const { gl } = this;
    const texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texStorage2D(gl.TEXTURE_2D, 9, format, width, height);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    const buffer = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, buffer);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    return { texture, buffer };
  }

  texture(source, plain = false) {
    const { gl } = this;
    const texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
    gl.texImage2D(gl.TEXTURE_2D, 0, plain ? gl.RGBA8 : gl.SRGB8_ALPHA8, gl.RGBA, gl.UNSIGNED_BYTE, source);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    if (this.sharp) gl.texParameteri(gl.TEXTURE_2D, this.sharp.TEXTURE_MAX_ANISOTROPY_EXT, 16);
    return { texture, width: source.width, height: source.height };
  }

  use(name, values) {
    const { gl } = this;
    const { made, places } = this.programs[name];
    gl.useProgram(made);
    let unit = 0;
    for (const [key, value] of Object.entries(values)) {
      const place = places[key];
      if (!place) continue;
      if (place.type === gl.SAMPLER_2D) {
        gl.activeTexture(gl.TEXTURE0 + unit);
        gl.bindTexture(gl.TEXTURE_2D, value);
        gl.uniform1i(place.at, unit);
        unit += 1;
      } else if (place.type === gl.FLOAT_MAT4) gl.uniformMatrix4fv(place.at, false, value);
      else if (place.type === gl.FLOAT_VEC4) gl.uniform4fv(place.at, value);
      else if (place.type === gl.FLOAT_VEC3) gl.uniform3fv(place.at, value.slice(0, 3));
      else if (place.type === gl.FLOAT_VEC2) gl.uniform2fv(place.at, value);
      else if (place.type === gl.INT_VEC2) gl.uniform2iv(place.at, value);
      else gl.uniform1f(place.at, value);
    }
  }

  draw(item, vp, camera) {
    const { gl } = this;
    let { model } = item;
    if (item.ball) {
      const { at, size } = item.ball;
      model = [...scale(camera.right, size), 0, ...scale(camera.up, size), 0, 0, 0, 1, 0, ...at, 1];
    }
    if (item.from) {
      const along = sub(item.to, item.from);
      const middle = scale(add(item.from, item.to), 0.5);
      const across = unit(cross(along, sub(camera.eye, middle)));
      model = [...along, 0, ...scale(across, item.width), 0, 0, 0, 1, 0, ...middle, 1];
    }
    const values = {
      crop: [0, 0, 1, 1], gain: 1, stencil: 0, blur: 0, tint: [1, 1, 1, 1], fade: [-1, 0, -1, 0], ends: [0, 0], dash: 0, core: 0.5, halo: 0,
      ...item, vp, model,
    };
    if (item.picture) {
      values.picture = item.picture.texture;
      values.texel = [1 / item.picture.width, 1 / item.picture.height];
    }
    this.use(item.kind, values);
    if (item.kind === "shards") gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, item.grid[0] * item.grid[1]);
    else gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }

  layer(items, vp, camera) {
    const { gl } = this;
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    for (const item of items) this.draw(item, vp, camera);
    gl.disable(gl.BLEND);
  }

  into(target) {
    const { gl } = this;
    gl.bindFramebuffer(gl.FRAMEBUFFER, target ? target.buffer : null);
    gl.viewport(0, 0, WIDTH, HEIGHT);
  }

  mips(target) {
    const { gl } = this;
    gl.bindTexture(gl.TEXTURE_2D, target.texture);
    gl.generateMipmap(gl.TEXTURE_2D);
  }

  render(moment, samples, number) {
    const { gl } = this;
    this.into(this.sum);
    gl.clearColor(0, 0, 0, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
    let light = 1;
    for (let i = 0; i < samples; i += 1) {
      const shot = moment((i + 0.5) / samples - 0.5);
      light = shot.light ?? 1;
      const lead = view(shot.eye, shot.target, shot.roll);
      const angle = 2 * Math.PI * halton(i + 1, 3);
      const wide = Math.sqrt(halton(i + 1, 2)) * (shot.aperture ?? 0);
      const eye = add(shot.eye, add(scale(lead.right, Math.cos(angle) * wide), scale(lead.up, Math.sin(angle) * wide)));
      const seen = view(eye, shot.target, shot.roll);
      const camera = { ...seen, eye };
      const nudge = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, (halton(i + 1, 5) - 0.5) * (2 / WIDTH), (halton(i + 1, 7) - 0.5) * (2 / HEIGHT), 0, 1];
      const vp = times(nudge, times(lens(shot.fov ?? 28, WIDTH / HEIGHT, 0.05, 200), seen.matrix));
      const wet = shot.wet ?? true;
      if (wet) {
        this.into(this.mirror);
        gl.clear(gl.COLOR_BUFFER_BIT);
        const turned = { eye: [eye[0], -eye[1], eye[2]], right: seen.right, up: [-seen.up[0], seen.up[1], -seen.up[2]] };
        this.layer(shot.items.filter((item) => !item.dry), times(vp, FLIP), turned);
        this.mips(this.mirror);
      }
      this.into(this.scene);
      this.use("water", { back: inverse(vp), eye, time: shot.time, wet: wet ? 1 : 0, dusk: shot.dusk ?? 1, ring: shot.ring ?? [0, 0, 0, 0], mirror: this.mirror.texture });
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      this.layer(shot.items, vp, camera);
      const flat = [2 / (WIDTH / HEIGHT), 0, 0, 0, 0, 2, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
      this.layer(shot.over ?? [], flat, { eye: [0, 0, 1], right: [1, 0, 0], up: [0, 1, 0] });
      this.into(this.sum);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE);
      this.use("copy", { picture: this.scene.texture, gain: 1 / samples });
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.disable(gl.BLEND);
    }
    this.mips(this.sum);
    this.into(null);
    this.use("finish", { picture: this.sum.texture, gain: 1, light, seed: number % 64 });
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  read() {
    const { gl } = this;
    gl.readPixels(0, 0, WIDTH, HEIGHT, gl.RGBA, gl.UNSIGNED_BYTE, this.pixels);
    return this.pixels;
  }
}
