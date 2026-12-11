use super::*;
use naga::back::wgsl::{WriterFlags, write_string};
use naga::valid::{Capabilities, ValidationFlags, Validator};

/// The module validates, and writes back to WGSL.
fn wgsl(module: &Module) -> String {
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(module)
        .unwrap_or_else(|e| panic!("the module validates: {e:?}"));
    write_string(module, &info, WriterFlags::empty())
        .unwrap_or_else(|e| panic!("the module writes back: {e:?}"))
}

/// The committed file is what the generator writes.
#[test]
fn the_committed_shader_ir_is_not_stale() {
    let generated = generate().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        include_str!("render/shader_ir.rs"),
        generated,
        "run `just shaders-write`"
    );
}

/// Each built module writes back to the WGSL that its parsed source
/// writes back to: the IR holds the same program.
#[test]
fn each_built_module_matches_its_parsed_source() {
    let built = [
        crate::render::shader_ir::solid(),
        crate::render::shader_ir::glyph(),
        crate::render::shader_ir::color_glyph(),
        crate::render::shader_ir::blit(),
        crate::render::shader_ir::image(),
    ];
    assert_eq!(built.len(), SHADERS.len());
    for (shader, built) in SHADERS.iter().zip(&built) {
        let parsed = naga::front::wgsl::parse_str(shader.source)
            .unwrap_or_else(|e| panic!("{}: {e}", shader.file));
        assert_eq!(wgsl(&parsed), wgsl(built), "{}", shader.file);
    }
}
