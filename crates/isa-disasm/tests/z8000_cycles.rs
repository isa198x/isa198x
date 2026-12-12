//! Z8000 cycles against MAME's Z8000 core, word by word.

/// MAME's opcode table (`emulators/multi-system/mame/src/devices/cpu/z8000/
/// z8000tbl.hxx`): first word, last word, step, nonsegmented cycles, handler.
#[rustfmt::skip]
const MAME: &[(u16, u16, u16, u32, &str)] = &[
    (0x0000, 0x000F, 1, 7, "Z00_0000_dddd_imm8"),
    (0x0010, 0x00FF, 1, 7, "Z00_ssN0_dddd"),
    (0x0100, 0x010F, 1, 7, "Z01_0000_dddd_imm16"),
    (0x0110, 0x01FF, 1, 7, "Z01_ssN0_dddd"),
    (0x0200, 0x020F, 1, 7, "Z02_0000_dddd_imm8"),
    (0x0210, 0x02FF, 1, 7, "Z02_ssN0_dddd"),
    (0x0300, 0x030F, 1, 7, "Z03_0000_dddd_imm16"),
    (0x0310, 0x03FF, 1, 7, "Z03_ssN0_dddd"),
    (0x0400, 0x040F, 1, 7, "Z04_0000_dddd_imm8"),
    (0x0410, 0x04FF, 1, 7, "Z04_ssN0_dddd"),
    (0x0500, 0x050F, 1, 7, "Z05_0000_dddd_imm16"),
    (0x0510, 0x05FF, 1, 7, "Z05_ssN0_dddd"),
    (0x0600, 0x060F, 1, 7, "Z06_0000_dddd_imm8"),
    (0x0610, 0x06FF, 1, 7, "Z06_ssN0_dddd"),
    (0x0700, 0x070F, 1, 7, "Z07_0000_dddd_imm16"),
    (0x0710, 0x07FF, 1, 7, "Z07_ssN0_dddd"),
    (0x0800, 0x080F, 1, 7, "Z08_0000_dddd_imm8"),
    (0x0810, 0x08FF, 1, 7, "Z08_ssN0_dddd"),
    (0x0900, 0x090F, 1, 7, "Z09_0000_dddd_imm16"),
    (0x0910, 0x09FF, 1, 7, "Z09_ssN0_dddd"),
    (0x0A00, 0x0A0F, 1, 7, "Z0A_0000_dddd_imm8"),
    (0x0A10, 0x0AFF, 1, 7, "Z0A_ssN0_dddd"),
    (0x0B00, 0x0B0F, 1, 7, "Z0B_0000_dddd_imm16"),
    (0x0B10, 0x0BFF, 1, 7, "Z0B_ssN0_dddd"),
    (0x0C10, 0x0CF0, 16, 12, "Z0C_ddN0_0000"),
    (0x0C11, 0x0CF1, 16, 11, "Z0C_ddN0_0001_imm8"),
    (0x0C12, 0x0CF2, 16, 12, "Z0C_ddN0_0010"),
    (0x0C14, 0x0CF4, 16, 8, "Z0C_ddN0_0100"),
    (0x0C15, 0x0CF5, 16, 7, "Z0C_ddN0_0101_imm8"),
    (0x0C16, 0x0CF6, 16, 11, "Z0C_ddN0_0110"),
    (0x0C18, 0x0CF8, 16, 8, "Z0C_ddN0_1000"),
    (0x0D10, 0x0DF0, 16, 12, "Z0D_ddN0_0000"),
    (0x0D11, 0x0DF1, 16, 11, "Z0D_ddN0_0001_imm16"),
    (0x0D12, 0x0DF2, 16, 12, "Z0D_ddN0_0010"),
    (0x0D14, 0x0DF4, 16, 8, "Z0D_ddN0_0100"),
    (0x0D15, 0x0DF5, 16, 11, "Z0D_ddN0_0101_imm16"),
    (0x0D16, 0x0DF6, 16, 11, "Z0D_ddN0_0110"),
    (0x0D18, 0x0DF8, 16, 8, "Z0D_ddN0_1000"),
    (0x0D19, 0x0DF9, 16, 12, "Z0D_ddN0_1001_imm16"),
    (0x0E00, 0x0EFF, 1, 10, "Z0E_imm8"),
    (0x0F00, 0x0FFF, 1, 10, "Z0F_imm8"),
    (0x1000, 0x100F, 1, 14, "Z10_0000_dddd_imm32"),
    (0x1010, 0x10FF, 1, 14, "Z10_ssN0_dddd"),
    (0x1111, 0x11FF, 1, 20, "Z11_ddN0_ssN0"),
    (0x1200, 0x120F, 1, 14, "Z12_0000_dddd_imm32"),
    (0x1210, 0x12FF, 1, 14, "Z12_ssN0_dddd"),
    (0x1311, 0x13FF, 1, 13, "Z13_ddN0_ssN0"),
    (0x1400, 0x140F, 1, 11, "Z14_0000_dddd_imm32"),
    (0x1410, 0x14FF, 1, 11, "Z14_ssN0_dddd"),
    (0x1511, 0x15FF, 1, 19, "Z15_ssN0_ddN0"),
    (0x1600, 0x160F, 1, 14, "Z16_0000_dddd_imm32"),
    (0x1610, 0x16FF, 1, 14, "Z16_ssN0_dddd"),
    (0x1711, 0x17FF, 1, 12, "Z17_ssN0_ddN0"),
    (0x1800, 0x180F, 1, 282, "Z18_00N0_dddd_imm32"),
    (0x1810, 0x18FF, 1, 282, "Z18_ssN0_dddd"),
    (0x1900, 0x190F, 1, 70, "Z19_0000_dddd_imm16"),
    (0x1910, 0x19FF, 1, 70, "Z19_ssN0_dddd"),
    (0x1A00, 0x1A0F, 1, 744, "Z1A_0000_dddd_imm32"),
    (0x1A10, 0x1AFF, 1, 744, "Z1A_ssN0_dddd"),
    (0x1B00, 0x1B0F, 1, 107, "Z1B_0000_dddd_imm16"),
    (0x1B10, 0x1BFF, 1, 107, "Z1B_ssN0_dddd"),
    (0x1C11, 0x1CF1, 16, 11, "Z1C_ssN0_0001_0000_dddd_0000_nmin1"),
    (0x1C18, 0x1CF8, 16, 13, "Z1C_ddN0_1000"),
    (0x1C19, 0x1CF9, 16, 11, "Z1C_ddN0_1001_0000_ssss_0000_nmin1"),
    (0x1D10, 0x1DFF, 1, 11, "Z1D_ddN0_ssss"),
    (0x1E10, 0x1EFF, 1, 10, "Z1E_ddN0_cccc"),
    (0x1F10, 0x1FF0, 16, 10, "Z1F_ddN0_0000"),
    (0x2000, 0x200F, 1, 7, "Z20_0000_dddd_imm8"),
    (0x2010, 0x20FF, 1, 7, "Z20_ssN0_dddd"),
    (0x2100, 0x210F, 1, 7, "Z21_0000_dddd_imm16"),
    (0x2110, 0x21FF, 1, 7, "Z21_ssN0_dddd"),
    (0x2200, 0x220F, 1, 10, "Z22_0000_ssss_0000_dddd_0000_0000"),
    (0x2210, 0x22FF, 1, 11, "Z22_ddN0_imm4"),
    (0x2300, 0x230F, 1, 10, "Z23_0000_ssss_0000_dddd_0000_0000"),
    (0x2310, 0x23FF, 1, 11, "Z23_ddN0_imm4"),
    (0x2400, 0x240F, 1, 10, "Z24_0000_ssss_0000_dddd_0000_0000"),
    (0x2410, 0x24FF, 1, 11, "Z24_ddN0_imm4"),
    (0x2500, 0x250F, 1, 10, "Z25_0000_ssss_0000_dddd_0000_0000"),
    (0x2510, 0x25FF, 1, 11, "Z25_ddN0_imm4"),
    (0x2600, 0x260F, 1, 10, "Z26_0000_ssss_0000_dddd_0000_0000"),
    (0x2610, 0x26FF, 1, 8, "Z26_ddN0_imm4"),
    (0x2700, 0x270F, 1, 10, "Z27_0000_ssss_0000_dddd_0000_0000"),
    (0x2710, 0x27FF, 1, 8, "Z27_ddN0_imm4"),
    (0x2810, 0x28FF, 1, 11, "Z28_ddN0_imm4m1"),
    (0x2910, 0x29FF, 1, 11, "Z29_ddN0_imm4m1"),
    (0x2A10, 0x2AFF, 1, 11, "Z2A_ddN0_imm4m1"),
    (0x2B10, 0x2BFF, 1, 11, "Z2B_ddN0_imm4m1"),
    (0x2C10, 0x2CFF, 1, 12, "Z2C_ssN0_dddd"),
    (0x2D10, 0x2DFF, 1, 12, "Z2D_ssN0_dddd"),
    (0x2E10, 0x2EFF, 1, 8, "Z2E_ddN0_ssss"),
    (0x2F10, 0x2FFF, 1, 8, "Z2F_ddN0_ssss"),
    (0x3000, 0x300F, 1, 14, "Z30_0000_dddd_dsp16"),
    (0x3010, 0x30FF, 1, 14, "Z30_ssN0_dddd_imm16"),
    (0x3100, 0x310F, 1, 14, "Z31_0000_dddd_dsp16"),
    (0x3110, 0x31FF, 1, 14, "Z31_ssN0_dddd_imm16"),
    (0x3200, 0x320F, 1, 14, "Z32_0000_ssss_dsp16"),
    (0x3210, 0x32FF, 1, 14, "Z32_ddN0_ssss_imm16"),
    (0x3300, 0x330F, 1, 14, "Z33_0000_ssss_dsp16"),
    (0x3310, 0x33FF, 1, 14, "Z33_ddN0_ssss_imm16"),
    (0x3400, 0x340F, 1, 15, "Z34_0000_dddd_dsp16"),
    (0x3410, 0x34FF, 1, 15, "Z34_ssN0_dddd_imm16"),
    (0x3500, 0x350F, 1, 17, "Z35_0000_dddd_dsp16"),
    (0x3510, 0x35FF, 1, 17, "Z35_ssN0_dddd_imm16"),
    (0x3600, 0x3600, 1, 2, "Z36_0000_0000"),
    (0x3601, 0x36FF, 1, 10, "Z36_imm8"),
    (0x3700, 0x370F, 1, 17, "Z37_0000_ssss_dsp16"),
    (0x3710, 0x37FF, 1, 17, "Z37_ddN0_ssss_imm16"),
    (0x3800, 0x38FF, 1, 10, "Z38_imm8"),
    (0x3910, 0x39F0, 16, 12, "Z39_ssN0_0000"),
    (0x3A00, 0x3AF0, 16, 21, "Z3A_ssss_0000_0000_aaaa_dddd_x000"),
    (0x3A01, 0x3AF1, 16, 21, "Z3A_ssss_0001_0000_aaaa_dddd_x000"),
    (0x3A02, 0x3AF2, 16, 21, "Z3A_ssss_0010_0000_aaaa_dddd_x000"),
    (0x3A03, 0x3AF3, 16, 21, "Z3A_ssss_0011_0000_aaaa_dddd_x000"),
    (0x3A04, 0x3AF4, 16, 10, "Z3A_dddd_0100_imm16"),
    (0x3A05, 0x3AF5, 16, 10, "Z3A_dddd_0101_imm16"),
    (0x3A06, 0x3AF6, 16, 12, "Z3A_ssss_0110_imm16"),
    (0x3A07, 0x3AF7, 16, 12, "Z3A_ssss_0111_imm16"),
    (0x3A08, 0x3AF8, 16, 21, "Z3A_ssss_1000_0000_aaaa_dddd_x000"),
    (0x3A09, 0x3AF9, 16, 21, "Z3A_ssss_1001_0000_aaaa_dddd_x000"),
    (0x3A0A, 0x3AFA, 16, 21, "Z3A_ssss_1010_0000_aaaa_dddd_x000"),
    (0x3A0B, 0x3AFB, 16, 21, "Z3A_ssss_1011_0000_aaaa_dddd_x000"),
    (0x3B00, 0x3BF0, 16, 21, "Z3B_ssss_0000_0000_aaaa_dddd_x000"),
    (0x3B01, 0x3BF1, 16, 21, "Z3B_ssss_0001_0000_aaaa_dddd_x000"),
    (0x3B02, 0x3BF2, 16, 21, "Z3B_ssss_0010_0000_aaaa_dddd_x000"),
    (0x3B03, 0x3BF3, 16, 21, "Z3B_ssss_0011_0000_aaaa_dddd_x000"),
    (0x3B04, 0x3BF4, 16, 12, "Z3B_dddd_0100_imm16"),
    (0x3B05, 0x3BF5, 16, 12, "Z3B_dddd_0101_imm16"),
    (0x3B06, 0x3BF6, 16, 12, "Z3B_ssss_0110_imm16"),
    (0x3B07, 0x3BF7, 16, 12, "Z3B_ssss_0111_imm16"),
    (0x3B08, 0x3BF8, 16, 21, "Z3B_ssss_1000_0000_aaaa_dddd_x000"),
    (0x3B09, 0x3BF9, 16, 21, "Z3B_ssss_1001_0000_aaaa_dddd_x000"),
    (0x3B0A, 0x3BFA, 16, 21, "Z3B_ssss_1010_0000_aaaa_dddd_x000"),
    (0x3B0B, 0x3BFB, 16, 21, "Z3B_ssss_1011_0000_aaaa_dddd_x000"),
    (0x3C00, 0x3CFF, 1, 10, "Z3C_ssss_dddd"),
    (0x3D00, 0x3DFF, 1, 10, "Z3D_ssss_dddd"),
    (0x3E00, 0x3EFF, 1, 12, "Z3E_dddd_ssss"),
    (0x3F00, 0x3FFF, 1, 12, "Z3F_dddd_ssss"),
    (0x4000, 0x400F, 1, 9, "Z40_0000_dddd_addr"),
    (0x4010, 0x40FF, 1, 10, "Z40_ssN0_dddd_addr"),
    (0x4100, 0x410F, 1, 9, "Z41_0000_dddd_addr"),
    (0x4110, 0x41FF, 1, 10, "Z41_ssN0_dddd_addr"),
    (0x4200, 0x420F, 1, 9, "Z42_0000_dddd_addr"),
    (0x4210, 0x42FF, 1, 10, "Z42_ssN0_dddd_addr"),
    (0x4300, 0x430F, 1, 9, "Z43_0000_dddd_addr"),
    (0x4310, 0x43FF, 1, 10, "Z43_ssN0_dddd_addr"),
    (0x4400, 0x440F, 1, 9, "Z44_0000_dddd_addr"),
    (0x4410, 0x44FF, 1, 10, "Z44_ssN0_dddd_addr"),
    (0x4500, 0x450F, 1, 9, "Z45_0000_dddd_addr"),
    (0x4510, 0x45FF, 1, 10, "Z45_ssN0_dddd_addr"),
    (0x4600, 0x460F, 1, 9, "Z46_0000_dddd_addr"),
    (0x4610, 0x46FF, 1, 10, "Z46_ssN0_dddd_addr"),
    (0x4700, 0x470F, 1, 9, "Z47_0000_dddd_addr"),
    (0x4710, 0x47FF, 1, 10, "Z47_ssN0_dddd_addr"),
    (0x4800, 0x480F, 1, 9, "Z48_0000_dddd_addr"),
    (0x4810, 0x48FF, 1, 10, "Z48_ssN0_dddd_addr"),
    (0x4900, 0x490F, 1, 9, "Z49_0000_dddd_addr"),
    (0x4910, 0x49FF, 1, 10, "Z49_ssN0_dddd_addr"),
    (0x4A00, 0x4A0F, 1, 9, "Z4A_0000_dddd_addr"),
    (0x4A10, 0x4AFF, 1, 10, "Z4A_ssN0_dddd_addr"),
    (0x4B00, 0x4B0F, 1, 9, "Z4B_0000_dddd_addr"),
    (0x4B10, 0x4BFF, 1, 10, "Z4B_ssN0_dddd_addr"),
    (0x4C00, 0x4C00, 1, 15, "Z4C_0000_0000_addr"),
    (0x4C01, 0x4C01, 1, 14, "Z4C_0000_0001_addr_imm8"),
    (0x4C02, 0x4C02, 1, 15, "Z4C_0000_0010_addr"),
    (0x4C04, 0x4C04, 1, 11, "Z4C_0000_0100_addr"),
    (0x4C05, 0x4C05, 1, 14, "Z4C_0000_0101_addr_imm8"),
    (0x4C06, 0x4C06, 1, 14, "Z4C_0000_0110_addr"),
    (0x4C08, 0x4C08, 1, 11, "Z4C_0000_1000_addr"),
    (0x4C10, 0x4CF0, 16, 16, "Z4C_ddN0_0000_addr"),
    (0x4C11, 0x4CF1, 16, 15, "Z4C_ddN0_0001_addr_imm8"),
    (0x4C12, 0x4CF2, 16, 16, "Z4C_ddN0_0010_addr"),
    (0x4C14, 0x4CF4, 16, 12, "Z4C_ddN0_0100_addr"),
    (0x4C15, 0x4CF5, 16, 15, "Z4C_ddN0_0101_addr_imm8"),
    (0x4C16, 0x4CF6, 16, 15, "Z4C_ddN0_0110_addr"),
    (0x4C18, 0x4CF8, 16, 12, "Z4C_ddN0_1000_addr"),
    (0x4D00, 0x4D00, 1, 15, "Z4D_0000_0000_addr"),
    (0x4D01, 0x4D01, 1, 14, "Z4D_0000_0001_addr_imm16"),
    (0x4D02, 0x4D02, 1, 15, "Z4D_0000_0010_addr"),
    (0x4D04, 0x4D04, 1, 11, "Z4D_0000_0100_addr"),
    (0x4D05, 0x4D05, 1, 14, "Z4D_0000_0101_addr_imm16"),
    (0x4D06, 0x4D06, 1, 14, "Z4D_0000_0110_addr"),
    (0x4D08, 0x4D08, 1, 11, "Z4D_0000_1000_addr"),
    (0x4D10, 0x4DF0, 16, 16, "Z4D_ddN0_0000_addr"),
    (0x4D11, 0x4DF1, 16, 15, "Z4D_ddN0_0001_addr_imm16"),
    (0x4D12, 0x4DF2, 16, 16, "Z4D_ddN0_0010_addr"),
    (0x4D14, 0x4DF4, 16, 12, "Z4D_ddN0_0100_addr"),
    (0x4D15, 0x4DF5, 16, 15, "Z4D_ddN0_0101_addr_imm16"),
    (0x4D16, 0x4DF6, 16, 15, "Z4D_ddN0_0110_addr"),
    (0x4D18, 0x4DF8, 16, 12, "Z4D_ddN0_1000_addr"),
    (0x4E11, 0x4EF0, 16, 12, "Z4E_ddN0_ssN0_addr"),
    (0x5000, 0x500F, 1, 15, "Z50_0000_dddd_addr"),
    (0x5010, 0x50FF, 1, 16, "Z50_ssN0_dddd_addr"),
    (0x5110, 0x51F0, 16, 21, "Z51_ddN0_0000_addr"),
    (0x5111, 0x51F1, 16, 21, "Z51_ddN0_ssN0_addr"),
    (0x5112, 0x51F2, 16, 21, "Z51_ddN0_ssN0_addr"),
    (0x5113, 0x51F3, 16, 21, "Z51_ddN0_ssN0_addr"),
    (0x5114, 0x51F4, 16, 21, "Z51_ddN0_ssN0_addr"),
    (0x5115, 0x51F5, 16, 21, "Z51_ddN0_ssN0_addr"),
    (0x5116, 0x51F6, 16, 21, "Z51_ddN0_ssN0_addr"),
    (0x5117, 0x51F7, 16, 21, "Z51_ddN0_ssN0_addr"),
    (0x5118, 0x51F8, 16, 21, "Z51_ddN0_ssN0_addr"),
    (0x5119, 0x51F9, 16, 21, "Z51_ddN0_ssN0_addr"),
    (0x511A, 0x51FA, 16, 21, "Z51_ddN0_ssN0_addr"),
    (0x511B, 0x51FB, 16, 21, "Z51_ddN0_ssN0_addr"),
    (0x511C, 0x51FC, 16, 21, "Z51_ddN0_ssN0_addr"),
    (0x511D, 0x51FD, 16, 21, "Z51_ddN0_ssN0_addr"),
    (0x511E, 0x51FE, 16, 21, "Z51_ddN0_ssN0_addr"),
    (0x511F, 0x51FF, 16, 21, "Z51_ddN0_ssN0_addr"),
    (0x5200, 0x520F, 1, 15, "Z52_0000_dddd_addr"),
    (0x5210, 0x52FF, 1, 16, "Z52_ssN0_dddd_addr"),
    (0x5310, 0x53F0, 16, 14, "Z53_ddN0_0000_addr"),
    (0x5311, 0x53F1, 16, 14, "Z53_ddN0_ssN0_addr"),
    (0x5312, 0x53F2, 16, 14, "Z53_ddN0_ssN0_addr"),
    (0x5313, 0x53F3, 16, 14, "Z53_ddN0_ssN0_addr"),
    (0x5314, 0x53F4, 16, 14, "Z53_ddN0_ssN0_addr"),
    (0x5315, 0x53F5, 16, 14, "Z53_ddN0_ssN0_addr"),
    (0x5316, 0x53F6, 16, 14, "Z53_ddN0_ssN0_addr"),
    (0x5317, 0x53F7, 16, 14, "Z53_ddN0_ssN0_addr"),
    (0x5318, 0x53F8, 16, 14, "Z53_ddN0_ssN0_addr"),
    (0x5319, 0x53F9, 16, 14, "Z53_ddN0_ssN0_addr"),
    (0x531A, 0x53FA, 16, 14, "Z53_ddN0_ssN0_addr"),
    (0x531B, 0x53FB, 16, 14, "Z53_ddN0_ssN0_addr"),
    (0x531C, 0x53FC, 16, 14, "Z53_ddN0_ssN0_addr"),
    (0x531D, 0x53FD, 16, 14, "Z53_ddN0_ssN0_addr"),
    (0x531E, 0x53FE, 16, 14, "Z53_ddN0_ssN0_addr"),
    (0x531F, 0x53FF, 16, 14, "Z53_ddN0_ssN0_addr"),
    (0x5400, 0x540F, 1, 12, "Z54_0000_dddd_addr"),
    (0x5410, 0x54FF, 1, 13, "Z54_ssN0_dddd_addr"),
    (0x5510, 0x55F0, 16, 23, "Z55_ssN0_0000_addr"),
    (0x5511, 0x55F1, 16, 23, "Z55_ssN0_ddN0_addr"),
    (0x5512, 0x55F2, 16, 23, "Z55_ssN0_ddN0_addr"),
    (0x5513, 0x55F3, 16, 23, "Z55_ssN0_ddN0_addr"),
    (0x5514, 0x55F4, 16, 23, "Z55_ssN0_ddN0_addr"),
    (0x5515, 0x55F5, 16, 23, "Z55_ssN0_ddN0_addr"),
    (0x5516, 0x55F6, 16, 23, "Z55_ssN0_ddN0_addr"),
    (0x5517, 0x55F7, 16, 23, "Z55_ssN0_ddN0_addr"),
    (0x5518, 0x55F8, 16, 23, "Z55_ssN0_ddN0_addr"),
    (0x5519, 0x55F9, 16, 23, "Z55_ssN0_ddN0_addr"),
    (0x551A, 0x55FA, 16, 23, "Z55_ssN0_ddN0_addr"),
    (0x551B, 0x55FB, 16, 23, "Z55_ssN0_ddN0_addr"),
    (0x551C, 0x55FC, 16, 23, "Z55_ssN0_ddN0_addr"),
    (0x551D, 0x55FD, 16, 23, "Z55_ssN0_ddN0_addr"),
    (0x551E, 0x55FE, 16, 23, "Z55_ssN0_ddN0_addr"),
    (0x551F, 0x55FF, 16, 23, "Z55_ssN0_ddN0_addr"),
    (0x5600, 0x560F, 1, 15, "Z56_0000_dddd_addr"),
    (0x5610, 0x56FF, 1, 16, "Z56_ssN0_dddd_addr"),
    (0x5710, 0x57F0, 16, 16, "Z57_ssN0_0000_addr"),
    (0x5711, 0x57F1, 16, 16, "Z57_ssN0_ddN0_addr"),
    (0x5712, 0x57F2, 16, 16, "Z57_ssN0_ddN0_addr"),
    (0x5713, 0x57F3, 16, 16, "Z57_ssN0_ddN0_addr"),
    (0x5714, 0x57F4, 16, 16, "Z57_ssN0_ddN0_addr"),
    (0x5715, 0x57F5, 16, 16, "Z57_ssN0_ddN0_addr"),
    (0x5716, 0x57F6, 16, 16, "Z57_ssN0_ddN0_addr"),
    (0x5717, 0x57F7, 16, 16, "Z57_ssN0_ddN0_addr"),
    (0x5718, 0x57F8, 16, 16, "Z57_ssN0_ddN0_addr"),
    (0x5719, 0x57F9, 16, 16, "Z57_ssN0_ddN0_addr"),
    (0x571A, 0x57FA, 16, 16, "Z57_ssN0_ddN0_addr"),
    (0x571B, 0x57FB, 16, 16, "Z57_ssN0_ddN0_addr"),
    (0x571C, 0x57FC, 16, 16, "Z57_ssN0_ddN0_addr"),
    (0x571D, 0x57FD, 16, 16, "Z57_ssN0_ddN0_addr"),
    (0x571E, 0x57FE, 16, 16, "Z57_ssN0_ddN0_addr"),
    (0x571F, 0x57FF, 16, 16, "Z57_ssN0_ddN0_addr"),
    (0x5800, 0x580F, 1, 283, "Z58_0000_dddd_addr"),
    (0x5810, 0x58FF, 1, 284, "Z58_ssN0_dddd_addr"),
    (0x5900, 0x590F, 1, 71, "Z59_0000_dddd_addr"),
    (0x5910, 0x59FF, 1, 72, "Z59_ssN0_dddd_addr"),
    (0x5A00, 0x5A0F, 1, 745, "Z5A_0000_dddd_addr"),
    (0x5A10, 0x5AFF, 1, 746, "Z5A_ssN0_dddd_addr"),
    (0x5B00, 0x5B0F, 1, 108, "Z5B_0000_dddd_addr"),
    (0x5B10, 0x5BFF, 1, 109, "Z5B_ssN0_dddd_addr"),
    (0x5C01, 0x5C01, 1, 14, "Z5C_0000_0001_0000_dddd_0000_nmin1_addr"),
    (0x5C08, 0x5C08, 1, 16, "Z5C_0000_1000_addr"),
    (0x5C09, 0x5C09, 1, 14, "Z5C_0000_1001_0000_ssss_0000_nmin1_addr"),
    (0x5C11, 0x5CF1, 16, 15, "Z5C_ssN0_0001_0000_dddd_0000_nmin1_addr"),
    (0x5C18, 0x5CF8, 16, 17, "Z5C_ddN0_1000_addr"),
    (0x5C19, 0x5CF9, 16, 15, "Z5C_ddN0_1001_0000_ssN0_0000_nmin1_addr"),
    (0x5D00, 0x5D0F, 1, 15, "Z5D_0000_ssss_addr"),
    (0x5D10, 0x5DFF, 1, 14, "Z5D_ddN0_ssss_addr"),
    (0x5E00, 0x5E0F, 1, 7, "Z5E_0000_cccc_addr"),
    (0x5E10, 0x5EFF, 1, 8, "Z5E_ddN0_cccc_addr"),
    (0x5F00, 0x5F00, 1, 12, "Z5F_0000_0000_addr"),
    (0x5F10, 0x5FF0, 16, 13, "Z5F_ddN0_0000_addr"),
    (0x6000, 0x600F, 1, 9, "Z60_0000_dddd_addr"),
    (0x6010, 0x60FF, 1, 10, "Z60_ssN0_dddd_addr"),
    (0x6100, 0x610F, 1, 9, "Z61_0000_dddd_addr"),
    (0x6110, 0x61FF, 1, 10, "Z61_ssN0_dddd_addr"),
    (0x6200, 0x620F, 1, 13, "Z62_0000_imm4_addr"),
    (0x6210, 0x62FF, 1, 14, "Z62_ddN0_imm4_addr"),
    (0x6300, 0x630F, 1, 13, "Z63_0000_imm4_addr"),
    (0x6310, 0x63FF, 1, 14, "Z63_ddN0_imm4_addr"),
    (0x6400, 0x640F, 1, 13, "Z64_0000_imm4_addr"),
    (0x6410, 0x64FF, 1, 14, "Z64_ddN0_imm4_addr"),
    (0x6500, 0x650F, 1, 13, "Z65_0000_imm4_addr"),
    (0x6510, 0x65FF, 1, 14, "Z65_ddN0_imm4_addr"),
    (0x6600, 0x660F, 1, 10, "Z66_0000_imm4_addr"),
    (0x6610, 0x66FF, 1, 11, "Z66_ddN0_imm4_addr"),
    (0x6700, 0x670F, 1, 10, "Z67_0000_imm4_addr"),
    (0x6710, 0x67FF, 1, 11, "Z67_ddN0_imm4_addr"),
    (0x6800, 0x680F, 1, 13, "Z68_0000_imm4m1_addr"),
    (0x6810, 0x68FF, 1, 14, "Z68_ddN0_imm4m1_addr"),
    (0x6900, 0x690F, 1, 13, "Z69_0000_imm4m1_addr"),
    (0x6910, 0x69FF, 1, 14, "Z69_ddN0_imm4m1_addr"),
    (0x6A00, 0x6A0F, 1, 13, "Z6A_0000_imm4m1_addr"),
    (0x6A10, 0x6AFF, 1, 14, "Z6A_ddN0_imm4m1_addr"),
    (0x6B00, 0x6B0F, 1, 13, "Z6B_0000_imm4m1_addr"),
    (0x6B10, 0x6BFF, 1, 14, "Z6B_ddN0_imm4m1_addr"),
    (0x6C00, 0x6C0F, 1, 15, "Z6C_0000_dddd_addr"),
    (0x6C10, 0x6CFF, 1, 16, "Z6C_ssN0_dddd_addr"),
    (0x6D00, 0x6D0F, 1, 15, "Z6D_0000_dddd_addr"),
    (0x6D10, 0x6DFF, 1, 16, "Z6D_ssN0_dddd_addr"),
    (0x6E00, 0x6E0F, 1, 11, "Z6E_0000_ssss_addr"),
    (0x6E10, 0x6EFF, 1, 11, "Z6E_ddN0_ssss_addr"),
    (0x6F00, 0x6F0F, 1, 11, "Z6F_0000_ssss_addr"),
    (0x6F10, 0x6FFF, 1, 12, "Z6F_ddN0_ssss_addr"),
    (0x7010, 0x70FF, 1, 14, "Z70_ssN0_dddd_0000_xxxx_0000_0000"),
    (0x7110, 0x71FF, 1, 14, "Z71_ssN0_dddd_0000_xxxx_0000_0000"),
    (0x7210, 0x72FF, 1, 14, "Z72_ddN0_ssss_0000_xxxx_0000_0000"),
    (0x7310, 0x73FF, 1, 14, "Z73_ddN0_ssss_0000_xxxx_0000_0000"),
    (0x7410, 0x74FF, 1, 15, "Z74_ssN0_dddd_0000_xxxx_0000_0000"),
    (0x7510, 0x75FF, 1, 17, "Z75_ssN0_dddd_0000_xxxx_0000_0000"),
    (0x7600, 0x760F, 1, 12, "Z76_0000_dddd_addr"),
    (0x7610, 0x76FF, 1, 13, "Z76_ssN0_dddd_addr"),
    (0x7710, 0x77FF, 1, 17, "Z77_ddN0_ssss_0000_xxxx_0000_0000"),
    (0x7800, 0x78FF, 1, 10, "Z78_imm8"),
    (0x7900, 0x7900, 1, 16, "Z79_0000_0000_addr"),
    (0x7910, 0x79F0, 16, 17, "Z79_ssN0_0000_addr"),
    (0x7A00, 0x7A00, 1, 8, "Z7A_0000_0000"),
    (0x7B00, 0x7B00, 1, 13, "Z7B_0000_0000"),
    (0x7B08, 0x7B08, 1, 5, "Z7B_0000_1000"),
    (0x7B09, 0x7B09, 1, 5, "Z7B_0000_1001"),
    (0x7B0A, 0x7B0A, 1, 7, "Z7B_0000_1010"),
    (0x7B0D, 0x7BFD, 16, 12, "Z7B_dddd_1101"),
    (0x7C00, 0x7C03, 1, 7, "Z7C_0000_00ii"),
    (0x7C04, 0x7C07, 1, 7, "Z7C_0000_01ii"),
    (0x7D00, 0x7DF0, 16, 7, "Z7D_dddd_0ccc"),
    (0x7D01, 0x7DF1, 16, 7, "Z7D_dddd_0ccc"),
    (0x7D02, 0x7DF2, 16, 7, "Z7D_dddd_0ccc"),
    (0x7D03, 0x7DF3, 16, 7, "Z7D_dddd_0ccc"),
    (0x7D04, 0x7DF4, 16, 7, "Z7D_dddd_0ccc"),
    (0x7D05, 0x7DF5, 16, 7, "Z7D_dddd_0ccc"),
    (0x7D06, 0x7DF6, 16, 7, "Z7D_dddd_0ccc"),
    (0x7D07, 0x7DF7, 16, 7, "Z7D_dddd_0ccc"),
    (0x7D08, 0x7DF8, 16, 7, "Z7D_ssss_1ccc"),
    (0x7D09, 0x7DF9, 16, 7, "Z7D_ssss_1ccc"),
    (0x7D0A, 0x7DFA, 16, 7, "Z7D_ssss_1ccc"),
    (0x7D0B, 0x7DFB, 16, 7, "Z7D_ssss_1ccc"),
    (0x7D0C, 0x7DFC, 16, 7, "Z7D_ssss_1ccc"),
    (0x7D0D, 0x7DFD, 16, 7, "Z7D_ssss_1ccc"),
    (0x7D0E, 0x7DFE, 16, 7, "Z7D_ssss_1ccc"),
    (0x7D0F, 0x7DFF, 16, 7, "Z7D_ssss_1ccc"),
    (0x7E00, 0x7EFF, 1, 10, "Z7E_imm8"),
    (0x7F00, 0x7FFF, 1, 33, "Z7F_imm8"),
    (0x8000, 0x80FF, 1, 4, "Z80_ssss_dddd"),
    (0x8100, 0x81FF, 1, 4, "Z81_ssss_dddd"),
    (0x8200, 0x82FF, 1, 4, "Z82_ssss_dddd"),
    (0x8300, 0x83FF, 1, 4, "Z83_ssss_dddd"),
    (0x8400, 0x84FF, 1, 4, "Z84_ssss_dddd"),
    (0x8500, 0x85FF, 1, 4, "Z85_ssss_dddd"),
    (0x8600, 0x86FF, 1, 4, "Z86_ssss_dddd"),
    (0x8700, 0x87FF, 1, 4, "Z87_ssss_dddd"),
    (0x8800, 0x88FF, 1, 4, "Z88_ssss_dddd"),
    (0x8900, 0x89FF, 1, 4, "Z89_ssss_dddd"),
    (0x8A00, 0x8AFF, 1, 4, "Z8A_ssss_dddd"),
    (0x8B00, 0x8BFF, 1, 4, "Z8B_ssss_dddd"),
    (0x8C00, 0x8CF0, 16, 7, "Z8C_dddd_0000"),
    (0x8C02, 0x8CF2, 16, 7, "Z8C_dddd_0010"),
    (0x8C04, 0x8CF4, 16, 7, "Z8C_dddd_0100"),
    (0x8C06, 0x8CF6, 16, 7, "Z8C_dddd_0110"),
    (0x8C01, 0x8CF1, 16, 7, "Z8C_dddd_0001"),
    (0x8C08, 0x8CF8, 16, 7, "Z8C_dddd_1000"),
    (0x8C09, 0x8CF9, 16, 7, "Z8C_dddd_1001"),
    (0x8D00, 0x8DF0, 16, 7, "Z8D_dddd_0000"),
    (0x8D01, 0x8DF1, 16, 7, "Z8D_imm4_0001"),
    (0x8D02, 0x8DF2, 16, 7, "Z8D_dddd_0010"),
    (0x8D03, 0x8DF3, 16, 7, "Z8D_imm4_0011"),
    (0x8D04, 0x8DF4, 16, 7, "Z8D_dddd_0100"),
    (0x8D05, 0x8DF5, 16, 7, "Z8D_imm4_0101"),
    (0x8D06, 0x8DF6, 16, 7, "Z8D_dddd_0110"),
    (0x8D07, 0x8D07, 1, 7, "Z8D_0000_0111"),
    (0x8D08, 0x8DF8, 16, 7, "Z8D_dddd_1000"),
    (0x8E00, 0x8EFF, 1, 10, "Z8E_imm8"),
    (0x8F00, 0x8FFF, 1, 10, "Z8F_imm8"),
    (0x9000, 0x90FF, 1, 8, "Z90_ssss_dddd"),
    (0x9110, 0x91FF, 1, 12, "Z91_ddN0_ssss"),
    (0x9200, 0x92FF, 1, 8, "Z92_ssss_dddd"),
    (0x9310, 0x93FF, 1, 9, "Z93_ddN0_ssss"),
    (0x9400, 0x94FF, 1, 5, "Z94_ssss_dddd"),
    (0x9510, 0x95FF, 1, 12, "Z95_ssN0_dddd"),
    (0x9600, 0x96FF, 1, 8, "Z96_ssss_dddd"),
    (0x9710, 0x97FF, 1, 8, "Z97_ssN0_dddd"),
    (0x9800, 0x98FF, 1, 282, "Z98_ssss_dddd"),
    (0x9900, 0x99FF, 1, 70, "Z99_ssss_dddd"),
    (0x9A00, 0x9AFF, 1, 744, "Z9A_ssss_dddd"),
    (0x9B00, 0x9BFF, 1, 107, "Z9B_ssss_dddd"),
    (0x9C00, 0x9CF8, 8, 13, "Z9C_dddd_1000"),
    (0x9D00, 0x9DFF, 1, 10, "Z9D_imm8"),
    (0x9E00, 0x9E0F, 1, 10, "Z9E_0000_cccc"),
    (0x9F00, 0x9FFF, 1, 10, "Z9F_imm8"),
    (0xA000, 0xA0FF, 1, 3, "ZA0_ssss_dddd"),
    (0xA100, 0xA1FF, 1, 3, "ZA1_ssss_dddd"),
    (0xA200, 0xA2FF, 1, 4, "ZA2_dddd_imm4"),
    (0xA300, 0xA3FF, 1, 4, "ZA3_dddd_imm4"),
    (0xA400, 0xA4FF, 1, 4, "ZA4_dddd_imm4"),
    (0xA500, 0xA5FF, 1, 4, "ZA5_dddd_imm4"),
    (0xA600, 0xA6FF, 1, 4, "ZA6_dddd_imm4"),
    (0xA700, 0xA7FF, 1, 4, "ZA7_dddd_imm4"),
    (0xA800, 0xA8FF, 1, 4, "ZA8_dddd_imm4m1"),
    (0xA900, 0xA9FF, 1, 4, "ZA9_dddd_imm4m1"),
    (0xAA00, 0xAAFF, 1, 4, "ZAA_dddd_imm4m1"),
    (0xAB00, 0xABFF, 1, 4, "ZAB_dddd_imm4m1"),
    (0xAC00, 0xACFF, 1, 6, "ZAC_ssss_dddd"),
    (0xAD00, 0xADFF, 1, 6, "ZAD_ssss_dddd"),
    (0xAE00, 0xAEFF, 1, 5, "ZAE_dddd_cccc"),
    (0xAF00, 0xAFFF, 1, 5, "ZAF_dddd_cccc"),
    (0xB000, 0xB0F0, 16, 5, "ZB0_dddd_0000"),
    (0xB100, 0xB1F0, 16, 11, "ZB1_dddd_0000"),
    (0xB107, 0xB1F7, 16, 11, "ZB1_dddd_0111"),
    (0xB10A, 0xB1FA, 16, 11, "ZB1_dddd_1010"),
    (0xB200, 0xB2F0, 16, 6, "ZB2_dddd_00I0"),
    (0xB201, 0xB2F1, 16, 13, "ZB2_dddd_0001_imm8"),
    (0xB202, 0xB2F2, 16, 6, "ZB2_dddd_00I0"),
    (0xB203, 0xB2F3, 16, 15, "ZB2_dddd_0011_0000_ssss_0000_0000"),
    (0xB204, 0xB2F4, 16, 6, "ZB2_dddd_01I0"),
    (0xB206, 0xB2F6, 16, 6, "ZB2_dddd_01I0"),
    (0xB208, 0xB2F8, 16, 9, "ZB2_dddd_10I0"),
    (0xB209, 0xB2F9, 16, 13, "ZB2_dddd_1001_imm8"),
    (0xB20A, 0xB2FA, 16, 9, "ZB2_dddd_10I0"),
    (0xB20B, 0xB2FB, 16, 15, "ZB2_dddd_1011_0000_ssss_0000_0000"),
    (0xB20C, 0xB2FC, 16, 9, "ZB2_dddd_11I0"),
    (0xB20E, 0xB2FE, 16, 9, "ZB2_dddd_11I0"),
    (0xB300, 0xB3F0, 16, 6, "ZB3_dddd_00I0"),
    (0xB301, 0xB3F1, 16, 13, "ZB3_dddd_0001_imm8"),
    (0xB302, 0xB3F2, 16, 6, "ZB3_dddd_00I0"),
    (0xB303, 0xB3F3, 16, 15, "ZB3_dddd_0011_0000_ssss_0000_0000"),
    (0xB304, 0xB3F4, 16, 6, "ZB3_dddd_01I0"),
    (0xB305, 0xB3F5, 16, 13, "ZB3_dddd_0101_imm8"),
    (0xB306, 0xB3F6, 16, 6, "ZB3_dddd_01I0"),
    (0xB307, 0xB3F7, 16, 15, "ZB3_dddd_0111_0000_ssss_0000_0000"),
    (0xB308, 0xB3F8, 16, 6, "ZB3_dddd_10I0"),
    (0xB309, 0xB3F9, 16, 13, "ZB3_dddd_1001_imm8"),
    (0xB30A, 0xB3FA, 16, 6, "ZB3_dddd_10I0"),
    (0xB30B, 0xB3FB, 16, 15, "ZB3_dddd_1011_0000_ssss_0000_0000"),
    (0xB30C, 0xB3FC, 16, 6, "ZB3_dddd_11I0"),
    (0xB30D, 0xB3FD, 16, 13, "ZB3_dddd_1101_imm8"),
    (0xB30E, 0xB3FE, 16, 6, "ZB3_dddd_11I0"),
    (0xB30F, 0xB3FF, 16, 15, "ZB3_dddd_1111_0000_ssss_0000_0000"),
    (0xB400, 0xB4FF, 1, 5, "ZB4_ssss_dddd"),
    (0xB500, 0xB5FF, 1, 5, "ZB5_ssss_dddd"),
    (0xB600, 0xB6FF, 1, 5, "ZB6_ssss_dddd"),
    (0xB700, 0xB7FF, 1, 5, "ZB7_ssss_dddd"),
    (0xB810, 0xB8F0, 16, 25, "ZB8_ddN0_0000_0000_rrrr_ssN0_0000"),
    (0xB812, 0xB8F2, 16, 25, "ZB8_ddN0_0010_0000_rrrr_ssN0_0000"),
    (0xB814, 0xB8F4, 16, 25, "ZB8_ddN0_0100_0000_rrrr_ssN0_0000"),
    (0xB816, 0xB8F6, 16, 25, "ZB8_ddN0_0110_0000_rrrr_ssN0_1110"),
    (0xB818, 0xB8F8, 16, 25, "ZB8_ddN0_1000_0000_rrrr_ssN0_0000"),
    (0xB81A, 0xB8FA, 16, 25, "ZB8_ddN0_1010_0000_rrrr_ssN0_0000"),
    (0xB81C, 0xB8FC, 16, 25, "ZB8_ddN0_1100_0000_rrrr_ssN0_0000"),
    (0xB81E, 0xB8FE, 16, 25, "ZB8_ddN0_1110_0000_rrrr_ssN0_1110"),
    (0xB900, 0xB9FF, 16, 10, "ZB9_imm8"),
    (0xBA10, 0xBAF0, 16, 11, "ZBA_ssN0_0000_0000_rrrr_dddd_cccc"),
    (0xBA11, 0xBAF1, 16, 11, "ZBA_ssN0_0001_0000_rrrr_ddN0_x000"),
    (0xBA12, 0xBAF2, 16, 11, "ZBA_ssN0_0010_0000_rrrr_ddN0_cccc"),
    (0xBA14, 0xBAF4, 16, 11, "ZBA_ssN0_0100_0000_rrrr_dddd_cccc"),
    (0xBA16, 0xBAF6, 16, 11, "ZBA_ssN0_0110_0000_rrrr_ddN0_cccc"),
    (0xBA18, 0xBAF8, 16, 11, "ZBA_ssN0_1000_0000_rrrr_dddd_cccc"),
    (0xBA19, 0xBAF9, 16, 11, "ZBA_ssN0_1001_0000_rrrr_ddN0_x000"),
    (0xBA1A, 0xBAFA, 16, 11, "ZBA_ssN0_1010_0000_rrrr_ddN0_cccc"),
    (0xBA1C, 0xBAFC, 16, 11, "ZBA_ssN0_1100_0000_rrrr_dddd_cccc"),
    (0xBA1E, 0xBAFE, 16, 11, "ZBA_ssN0_1110_0000_rrrr_ddN0_cccc"),
    (0xBB10, 0xBBF0, 16, 11, "ZBB_ssN0_0000_0000_rrrr_dddd_cccc"),
    (0xBB11, 0xBBF1, 16, 11, "ZBB_ssN0_0001_0000_rrrr_ddN0_x000"),
    (0xBB12, 0xBBF2, 16, 11, "ZBB_ssN0_0010_0000_rrrr_ddN0_cccc"),
    (0xBB14, 0xBBF4, 16, 11, "ZBB_ssN0_0100_0000_rrrr_dddd_cccc"),
    (0xBB16, 0xBBF6, 16, 11, "ZBB_ssN0_0110_0000_rrrr_ddN0_cccc"),
    (0xBB18, 0xBBF8, 16, 11, "ZBB_ssN0_1000_0000_rrrr_dddd_cccc"),
    (0xBB19, 0xBBF9, 16, 11, "ZBB_ssN0_1001_0000_rrrr_ddN0_x000"),
    (0xBB1A, 0xBBFA, 16, 11, "ZBB_ssN0_1010_0000_rrrr_ddN0_cccc"),
    (0xBB1C, 0xBBFC, 16, 11, "ZBB_ssN0_1100_0000_rrrr_dddd_cccc"),
    (0xBB1E, 0xBBFE, 16, 11, "ZBB_ssN0_1110_0000_rrrr_ddN0_cccc"),
    (0xBC00, 0xBCFF, 1, 9, "ZBC_aaaa_bbbb"),
    (0xBD00, 0xBDFF, 1, 5, "ZBD_dddd_imm4"),
    (0xBE00, 0xBEFF, 1, 9, "ZBE_aaaa_bbbb"),
    (0xBF00, 0xBFFF, 1, 10, "ZBF_imm8"),
    (0xC000, 0xCFFF, 1, 5, "ZC_dddd_imm8"),
    (0xD000, 0xDFFF, 1, 10, "ZD_dsp12"),
    (0xE000, 0xEFFF, 1, 6, "ZE_cccc_dsp8"),
    (0xF000, 0xF07F, 1, 11, "ZF_dddd_0dsp7"),
    (0xF100, 0xF17F, 1, 11, "ZF_dddd_0dsp7"),
    (0xF200, 0xF27F, 1, 11, "ZF_dddd_0dsp7"),
    (0xF300, 0xF37F, 1, 11, "ZF_dddd_0dsp7"),
    (0xF400, 0xF47F, 1, 11, "ZF_dddd_0dsp7"),
    (0xF500, 0xF57F, 1, 11, "ZF_dddd_0dsp7"),
    (0xF600, 0xF67F, 1, 11, "ZF_dddd_0dsp7"),
    (0xF700, 0xF77F, 1, 11, "ZF_dddd_0dsp7"),
    (0xF800, 0xF87F, 1, 11, "ZF_dddd_0dsp7"),
    (0xF900, 0xF97F, 1, 11, "ZF_dddd_0dsp7"),
    (0xFA00, 0xFA7F, 1, 11, "ZF_dddd_0dsp7"),
    (0xFB00, 0xFB7F, 1, 11, "ZF_dddd_0dsp7"),
    (0xFC00, 0xFC7F, 1, 11, "ZF_dddd_0dsp7"),
    (0xFD00, 0xFD7F, 1, 11, "ZF_dddd_0dsp7"),
    (0xFE00, 0xFE7F, 1, 11, "ZF_dddd_0dsp7"),
    (0xFF00, 0xFF7F, 1, 11, "ZF_dddd_0dsp7"),
    (0xF080, 0xF0FF, 1, 11, "ZF_dddd_1dsp7"),
    (0xF180, 0xF1FF, 1, 11, "ZF_dddd_1dsp7"),
    (0xF280, 0xF2FF, 1, 11, "ZF_dddd_1dsp7"),
    (0xF380, 0xF3FF, 1, 11, "ZF_dddd_1dsp7"),
    (0xF480, 0xF4FF, 1, 11, "ZF_dddd_1dsp7"),
    (0xF580, 0xF5FF, 1, 11, "ZF_dddd_1dsp7"),
    (0xF680, 0xF6FF, 1, 11, "ZF_dddd_1dsp7"),
    (0xF780, 0xF7FF, 1, 11, "ZF_dddd_1dsp7"),
    (0xF880, 0xF8FF, 1, 11, "ZF_dddd_1dsp7"),
    (0xF980, 0xF9FF, 1, 11, "ZF_dddd_1dsp7"),
    (0xFA80, 0xFAFF, 1, 11, "ZF_dddd_1dsp7"),
    (0xFB80, 0xFBFF, 1, 11, "ZF_dddd_1dsp7"),
    (0xFC80, 0xFCFF, 1, 11, "ZF_dddd_1dsp7"),
    (0xFD80, 0xFDFF, 1, 11, "ZF_dddd_1dsp7"),
    (0xFE80, 0xFEFF, 1, 11, "ZF_dddd_1dsp7"),
    (0xFF80, 0xFFFF, 1, 11, "ZF_dddd_1dsp7"),
];

fn code(word: u32, handler: &str) -> Vec<u8> {
    // Extension words of zero, except a shift count of 1 so the count is
    // in range.
    let count = u8::from(handler.contains("imm"));
    vec![(word >> 8) as u8, word as u8, 0, count, 0, 0, 0, 0]
}

fn mame(word: u32) -> Option<u32> {
    MAME.iter().find_map(|&(first, last, step, cycles, _)| {
        let (f, l) = (u32::from(first), u32::from(last));
        (f <= word && word <= l && (word - f).is_multiple_of(u32::from(step))).then_some(cycles)
    })
}

/// MAME charges one figure per opcode, where the manual can give a range or
/// a formula, so a difference is accepted only when it fits one of these
/// mechanisms, each checked against the data rather than by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Why {
    /// The cost depends on data, and MAME's figure is one of the cases.
    WithinRange,
    /// MAME charges only the constant term of a `base + each·n` formula:
    /// a static shift's 13, a dynamic shift's 15, `LDM`'s 11, 14 or 15, or
    /// 11 for every block instruction, the constant of the block repeats'
    /// formulas. Its handlers loop over the count without charging for it.
    ConstantTerm,
    /// MAME charges a rotate by two bits the same as by one.
    RotateByOne,
    /// MAME prices a byte form apart from its word form, where Zilog (and
    /// Leventhal) give them the same.
    ByteFormSplit,
    /// MAME's figure is this instruction's figure in another memory mode.
    OtherMode,
}

fn why(word: u32, handler: &str, ours: (u32, Option<u32>), theirs: u32) -> Option<Why> {
    use isa::z8000::timing::{Model, Shape, Timing, timing};
    let bytes = code(word, handler);
    let text = isa198x_disasm::disassemble_z8000(&bytes, 0)[0].text.clone();
    let mnemonic = text.split(' ').next().unwrap_or_default();
    let ranged = match ours.1 {
        Some(hi) => ours.0 < hi && (ours.0..=hi).contains(&theirs),
        None => ours.0 <= theirs,
    };
    if ranged {
        return Some(Why::WithinRange);
    }
    let base_of = |m: &str, shapes: &[Shape]| match timing(m, shapes) {
        Some(Timing::PerCount { base, .. }) => Some(u32::from(base.get(Model::Nonsegmented))),
        _ => None,
    };
    let shapes = [
        [Shape::Register, Shape::Immediate].as_slice(),
        &[Shape::Indirect, Shape::Indirect, Shape::Register],
        &[Shape::Register, Shape::Indirect, Shape::Register],
    ];
    // The block instruction's repeating form: CPI -> CPIR, LDIB -> LDIRB.
    let upper = mnemonic.to_ascii_uppercase();
    let repeating = match upper.strip_suffix('B') {
        Some(stem) if !upper.ends_with("RB") => format!("{stem}RB"),
        _ if upper.ends_with('R') || upper.ends_with("RB") => upper.clone(),
        _ => format!("{upper}R"),
    };
    // The operands as the disassembly states them: `LDM`'s and the dynamic
    // shifts' constant terms are priced on exactly these.
    let stated: Vec<Shape> = text
        .split_once(' ')
        .map_or(vec![], |(_, o)| o.split(',').collect())
        .into_iter()
        .filter_map(|o: &str| {
            if o.starts_with('@') {
                Some(Shape::Indirect)
            } else if o.starts_with('#') {
                Some(Shape::Immediate)
            } else if o.contains('(') {
                Some(Shape::Indexed)
            } else if o.starts_with(|c: char| c.is_ascii_digit()) {
                Some(Shape::Direct)
            } else if o.starts_with('r') {
                Some(Shape::Register)
            } else {
                None
            }
        })
        .collect();
    if shapes
        .iter()
        .chain([stated.as_slice()].iter())
        .any(|s| base_of(&upper, s) == Some(theirs) || base_of(&repeating, s) == Some(theirs))
    {
        return Some(Why::ConstantTerm);
    }
    if let Some(Timing::Rotate { one, .. }) = timing(mnemonic, &[Shape::Register, Shape::Immediate])
        && u32::from(one.get(Model::Nonsegmented)) == theirs
    {
        return Some(Why::RotateByOne);
    }
    let partner = word | 0x0100;
    if partner != word
        && isa198x_disasm::z8000_cycles(&code(partner, handler), false) == Some(ours)
        && mame(partner) != Some(theirs)
    {
        return Some(Why::ByteFormSplit);
    }
    let memory = [Shape::Indirect, Shape::Direct, Shape::Indexed];
    let operands: Vec<&str> = text
        .split_once(' ')
        .map_or(vec![], |(_, o)| o.split(',').collect());
    let mode_of = |o: &str| {
        if o.starts_with('@') {
            Some(Shape::Indirect)
        } else if o.contains('(') {
            Some(Shape::Indexed)
        } else if o.starts_with(|c: char| c.is_ascii_digit()) {
            Some(Shape::Direct)
        } else if o.starts_with('r') {
            Some(Shape::Register)
        } else {
            None
        }
    };
    let ours_shapes: Vec<Shape> = operands.iter().filter_map(|o| mode_of(o)).collect();
    for (i, s) in ours_shapes.iter().enumerate() {
        if !memory.contains(s) {
            continue;
        }
        for other in memory {
            let mut variant = ours_shapes.clone();
            variant[i] = other;
            if other != *s
                && let Some(Timing::Fixed(c)) = timing(mnemonic, &variant)
                && u32::from(c.get(Model::Nonsegmented)) == theirs
            {
                return Some(Why::OtherMode);
            }
        }
    }
    None
}

/// MAME's Z8000 core is implementation precedent, not a Zilog source; its
/// agreement on 44,000 words is the check, and every difference must fit a
/// mechanism in [`Why`]. The words each mechanism absorbs are counted, so a
/// change in what they cover shows up here.
#[test]
fn mame_agrees_word_by_word() {
    let mut agree = 0;
    let mut explained = std::collections::BTreeMap::new();
    let mut unexplained = Vec::new();
    for &(first, last, step, cycles, handler) in MAME {
        let mut word = u32::from(first);
        while word <= u32::from(last) {
            if let Some(ours) = isa198x_disasm::z8000_cycles(&code(word, handler), false) {
                if ours == (cycles, Some(cycles)) {
                    agree += 1;
                } else if let Some(w) = why(word, handler, ours, cycles) {
                    *explained.entry(w).or_insert(0) += 1;
                } else {
                    unexplained.push(format!(
                        "{word:04X} {handler}: ours {ours:?}, MAME {cycles}"
                    ));
                }
            }
            word += u32::from(step);
        }
    }
    assert!(unexplained.is_empty(), "{}", unexplained.join("\n"));
    assert!(agree > 44_000, "{agree}");
    assert_eq!(
        explained.into_iter().collect::<Vec<_>>(),
        EXPLAINED.to_vec(),
        "words each mechanism explains"
    );
}

/// Words each mechanism explains. Observed, so the reader can check them:
/// within range, multiply, divide, `JP cc`, `RET cc`, `HALT`, `MREQ` and the
/// repeating I/O and translate instructions; constant term, the static and
/// dynamic shifts, `LDM` and every block instruction; rotate by one, the rotates; byte form
/// split, `INB`/`SINB` from a port, the indexed `LDB` store and the byte
/// `RLC`/`RRC` (Leventhal agrees with Zilog on all three); other mode, `OUT
/// @Rd` priced as the port form, and the `LDL` store with its direct and
/// indexed figures swapped (Leventhal agrees with Zilog on both).
const EXPLAINED: &[(Why, u32)] = &[
    (Why::WithinRange, 1631),
    (Why::ConstantTerm, 522),
    (Why::RotateByOne, 96),
    (Why::ByteFormSplit, 336),
    (Why::OtherMode, 608),
];

/// The forms MAME does not cover: segmented figures, the condition-less
/// branches, `LDB`'s one-word immediate, and counts the operands state.
#[test]
fn prices_what_the_operands_say() {
    use isa198x_disasm::z8000_cycles as cycles;
    // ADD R1,addr: 9 nonsegmented; 12 segmented, with asl's long offset.
    assert_eq!(cycles(&[0x41, 0x01, 0x12, 0x34], false), Some((9, Some(9))));
    assert_eq!(
        cycles(&[0x41, 0x01, 0x81, 0x00, 0x12, 0x34], true),
        Some((12, Some(12)))
    );
    // CALL @RR2 is 15 segmented, 10 not.
    assert_eq!(cycles(&[0x1F, 0x20], true), Some((15, Some(15))));
    // JP @R1 always branches: 10. RET always returns: 10, 13 segmented.
    assert_eq!(cycles(&[0x1E, 0x18], false), Some((10, Some(10))));
    assert_eq!(cycles(&[0x9E, 0x08], true), Some((13, Some(13))));
    // LDB RL1,#5: the one-word form is 5, the two-word form 7.
    assert_eq!(cycles(&[0xC9, 0x05], false), Some((5, Some(5))));
    assert_eq!(cycles(&[0x20, 0x09, 0x05, 0x05], false), Some((7, Some(7))));
    // SLA R1,#3: 13 + 3·3. RR R1,#2: 7.
    assert_eq!(
        cycles(&[0xB3, 0x19, 0x00, 0x03], false),
        Some((22, Some(22)))
    );
    assert_eq!(cycles(&[0xB3, 0x16], false), Some((7, Some(7))));
    // Data is not priced.
    assert_eq!(cycles(&[0x8D, 0x05], false), None);
}

/// One instruction's bytes for each pairing of a second word and what follows
/// it, in both models: enough variety that some pairing suits every family's
/// fixed layout (counts, register words, block controls, segmented addresses,
/// replicated byte immediates).
fn decodes_somehow(word: u32) -> bool {
    const SECOND: [u16; 13] = [
        0x0000, 0x0001, 0xFFFF, 0x00FF, 0x0102, 0x0200, 0x0505, 0x8000, 0x0218, 0x0018, 0x0008,
        0x021E, 0x1234,
    ];
    const REST: [[u8; 6]; 3] = [
        [0x80, 0x00, 0x12, 0x34, 0x05, 0x05],
        [0x05, 0x05, 0x05, 0x05, 0x05, 0x05],
        [0; 6],
    ];
    [false, true].into_iter().any(|seg| {
        SECOND.iter().any(|second| {
            REST.iter().any(|rest| {
                let mut code = vec![(word >> 8) as u8, word as u8];
                code.extend(second.to_be_bytes());
                code.extend(rest);
                let lines = if seg {
                    isa198x_disasm::disassemble_z8001(&code, 0x1000)
                } else {
                    isa198x_disasm::disassemble_z8000(&code, 0x1000)
                };
                !lines[0].text.starts_with("word")
            })
        })
    })
}

/// Every instruction MAME's table knows, we decode — checked against a source
/// independent of ours. `z8000_reach` holds the spec to our own transcription
/// of the manual's forms; this holds it to MAME's opcode table, so a form both
/// the transcription and the tables left out would still be caught.
///
/// MAME also accepts operand values we refuse, such as an odd register for a
/// pair or a byte bit number above 7, so the check is per handler: at least
/// one of its words must decode. A handler none of whose words decode is
/// accepted only where Zilog's own opcode map marks every one of its words
/// extended (an EPU template) or reserved. That is where MAME's `ext0e`,
/// `rsvd36` and the like sit, and where its `ldb` at `4E` sits too, against
/// the map's EXTEND INST.
#[test]
fn mame_knows_no_instruction_we_do_not() {
    // A handler can span several rows of the table, one per run of field
    // values; it is one instruction form however many rows it takes.
    let mut by_handler: std::collections::BTreeMap<&str, Vec<u32>> = Default::default();
    for &(first, last, step, _, handler) in MAME {
        by_handler
            .entry(handler)
            .or_default()
            .extend((u32::from(first)..=u32::from(last)).step_by(usize::from(step)));
    }
    let mut exempt = 0;
    let mut missing = Vec::new();
    for (handler, words) in &by_handler {
        if words.iter().any(|&w| decodes_somehow(w)) {
            continue;
        }
        if words
            .iter()
            .all(|&w| isa::z8000::extended_or_reserved(w as u16))
        {
            exempt += 1;
        } else {
            missing.push(format!("{handler} (e.g. {:04X})", words[0]));
        }
    }
    assert!(
        missing.is_empty(),
        "MAME decodes these and we do not:\n  {}",
        missing.join("\n  ")
    );
    // Observed: the four EPU templates MAME names `ext`, its `ldb` at `4E`,
    // eight `rsvd` handlers, and `bpt` in the reserved `36` slot.
    assert_eq!(exempt, 14, "handlers exempt as extended or reserved");
}

/// The other direction: nothing the opcode map marks extended or reserved
/// decodes as an instruction.
#[test]
fn nothing_extended_or_reserved_decodes() {
    let decoded: Vec<String> = (0..=0xFFFFu32)
        .filter(|&w| isa::z8000::extended_or_reserved(w as u16) && decodes_somehow(w))
        .map(|w| format!("{w:04X}"))
        .collect();
    assert!(
        decoded.is_empty(),
        "extended or reserved words decode: {}",
        decoded.join(" ")
    );
}

/// Only the first instruction counts: every first word, in both models, prices
/// the same with a long program behind it as with its own bytes alone.
#[test]
fn prices_the_first_instruction_alone() {
    // A segmented address, then byte immediates, then a run of `ADD R1,@R2`.
    let mut rest = vec![0x81, 0x00, 0x12, 0x34, 0x05, 0x05, 0x05, 0x05];
    rest.extend([0x01, 0x21].repeat(32));
    for word in 0..=0xFFFFu16 {
        let code = [word.to_be_bytes().as_slice(), &rest].concat();
        for seg in [false, true] {
            let lines = if seg {
                isa198x_disasm::disassemble_z8001(&code, 0)
            } else {
                isa198x_disasm::disassemble_z8000(&code, 0)
            };
            let first = &code[..lines[0].bytes.len()];
            assert_eq!(
                isa198x_disasm::z8000_cycles(&code, seg),
                isa198x_disasm::z8000_cycles(first, seg),
                "{word:04X}, seg {seg}: {}",
                lines[0].text
            );
        }
    }
}
