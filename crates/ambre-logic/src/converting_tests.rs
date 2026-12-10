use super::*;

/// `ARCH-125`: the decision. An instance past the bound is renewed, one
/// at the bound keeps its memory, and the host, which reports no
/// footprint, never renews.
#[test]
fn a_logic_instance_past_the_bound_is_renewed_and_the_host_never_is() {
    assert!(!renews(None));
    assert!(!renews(Some(LOGIC_RESET_FOOTPRINT)));
    assert!(renews(Some(LOGIC_RESET_FOOTPRINT.plus(Count::new(1)))));
}

/// `ARCH-125`: on the host the pass renews nothing, and every loaded
/// module stays ready for the next conversion.
#[test]
fn a_pass_on_the_host_keeps_every_loaded_module() {
    let mut converters = Converters::default();
    for family in [ConverterFamily::Markup, ConverterFamily::Pdf] {
        let module = ambre_core::Payload::new(Vec::new());
        let converter = Converter::load(family, &module).expect("the host links the engine");
        converters
            .slots
            .insert(family, ConverterSlot::Ready { converter, module });
    }
    converters.give_back();
    assert!(converters.ready(ConverterFamily::Markup).is_some());
    assert!(converters.ready(ConverterFamily::Pdf).is_some());
}
