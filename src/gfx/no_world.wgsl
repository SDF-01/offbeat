// Stands in for a song's own backdrops when no song has brought any (see `story.rs`).
fn story_scene(scene: u32, uv: vec2<f32>, q: vec2<f32>, aspect: f32, t: f32) -> vec3<f32> { return P[2].rgb * 0.3; }
fn story_bend(q: vec2<f32>, scene: u32, aspect: f32, t: f32) -> vec3<f32> { return vec3<f32>(q, 0.0); }
