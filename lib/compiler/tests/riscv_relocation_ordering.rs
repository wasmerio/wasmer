//! A RISC-V `PCREL_LO12_I` names the address of its paired `PCREL_HI20`, and the relocation list
//! is free to present the pair in either order. Linking must not depend on that order.

use wasmer_compiler::{
    FunctionExtent, link_module,
    types::relocation::{RelocationKind, RelocationLike, RelocationTarget},
    types::section::SectionIndex,
};
use wasmer_types::{
    Addend, CodeOffset, FunctionIndex, LocalFunctionIndex, ModuleInfo, entity::PrimaryMap,
};
use wasmer_vm::{FunctionBodyPtr, SectionBodyPtr};

/// Offset of the `auipc` the HI20 patches, within the section body.
const HI20_OFFSET: CodeOffset = 0;
/// Offset of the instruction the LO12 patches.
const LO12_OFFSET: CodeOffset = 4;
/// Chosen so both halves of the pair write a non-zero, distinguishable immediate.
const HI20_ADDEND: Addend = 0x12345;

struct TestRelocation {
    kind: RelocationKind,
    reloc_target: RelocationTarget,
    offset: CodeOffset,
    addend: Addend,
}

impl RelocationLike for TestRelocation {
    fn kind(&self) -> RelocationKind {
        self.kind
    }

    fn reloc_target(&self) -> RelocationTarget {
        self.reloc_target
    }

    fn offset(&self) -> CodeOffset {
        self.offset
    }

    fn addend(&self) -> Addend {
        self.addend
    }
}

/// Links `relocations` against a two-word section body and returns the patched words.
///
/// Both relocations target the section itself, so the LO12's `reloc_abs` is the section's base
/// address, which is the key the HI20 at offset 0 records itself under.
fn link_section(relocations: &[TestRelocation]) -> [u32; 2] {
    let mut body: [u32; 2] = [0, 0];

    let mut sections: PrimaryMap<SectionIndex, SectionBodyPtr> = PrimaryMap::new();
    let section = sections.push(SectionBodyPtr(body.as_mut_ptr() as *const u8));

    let functions: PrimaryMap<LocalFunctionIndex, FunctionExtent> = PrimaryMap::new();
    let trampolines: PrimaryMap<FunctionIndex, FunctionBodyPtr> = PrimaryMap::new();

    // Typed rather than `iter::empty()` so the two `impl Iterator` parameters can be inferred.
    let function_relocations: Vec<(LocalFunctionIndex, std::slice::Iter<'_, TestRelocation>)> =
        Vec::new();

    link_module(
        &ModuleInfo::default(),
        &functions,
        &trampolines,
        function_relocations.into_iter(),
        &sections,
        std::iter::once((section, relocations.iter())),
        section,
        0,
        &|_| None,
    );

    body
}

fn hi20(section: SectionIndex) -> TestRelocation {
    TestRelocation {
        kind: RelocationKind::RiscvPCRelHi20,
        reloc_target: RelocationTarget::CustomSection(section),
        offset: HI20_OFFSET,
        addend: HI20_ADDEND,
    }
}

fn lo12(section: SectionIndex, addend: Addend) -> TestRelocation {
    TestRelocation {
        kind: RelocationKind::RiscvPCRelLo12I,
        reloc_target: RelocationTarget::CustomSection(section),
        offset: LO12_OFFSET,
        addend,
    }
}

#[test]
fn lo12_links_the_same_whichever_order_the_pair_arrives_in() {
    let section = SectionIndex::from_u32(0);

    let hi20_first = link_section(&[hi20(section), lo12(section, 0)]);
    let lo12_first = link_section(&[lo12(section, 0), hi20(section)]);

    // HI20_ADDEND splits across the pair, 0x12 into the `auipc` and 0x345 into the instruction
    // the LO12 patches. Spelled out so a consistently wrong immediate fails too.
    assert_eq!(hi20_first, [0x0001_2000, 0x3450_0000]);
    assert_eq!(lo12_first, [0x0001_2000, 0x3450_0000]);
}

#[test]
#[should_panic(
    expected = "R_RISCV_PCREL_LO12_I relocation target must be a symbol with R_RISCV_PCREL_HI20"
)]
fn a_lo12_with_no_hi20_anywhere_still_fails() {
    let section = SectionIndex::from_u32(0);

    // Names an address no HI20 ever records itself under. Deferring must not turn this into a
    // silent write of a zero immediate.
    link_section(&[lo12(section, 0x999)]);
}
