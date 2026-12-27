//! Delphi's register calling convention and structured exception handling, both in assembler.

use crate::win;
use core::arch::global_asm;

pub const DELPHI_EXCEPTION: u32 = 0x0EED_FADE;
pub const AGENT_PANIC: u32 = 0xE0A6_E47A;

/// Call to a Delphi routine: first three words in EAX, EDX and ECX, the rest on the stack from
/// left to right, removed by the callee.
#[repr(C)]
pub struct Call {
    pub code: usize,
    pub eax: usize,
    pub edx: usize,
    pub ecx: usize,
    /// Words in push order.
    pub stack: *const usize,
    pub count: usize,
    pub out_eax: usize,
    pub out_edx: usize,
    /// Take the result from the floating point stack.
    pub float: usize,
    pub pad: usize,
    pub out_float: f64,
}

unsafe extern "C" {
    fn agent_delphi_call(c: *mut Call);
    fn agent_guard(f: unsafe extern "C" fn(*mut Call), arg: *mut Call) -> u32;
}

#[unsafe(no_mangle)]
static mut AGENT_FAULT_OBJECT: usize = 0;

global_asm!(
    // void agent_delphi_call(Call*)
    ".globl _agent_delphi_call",
    "_agent_delphi_call:",
    "push ebp",
    "mov ebp, esp",
    "push ebx",
    "push esi",
    "push edi",
    "mov ebx, [ebp + 8]",
    "mov esi, [ebx + 16]",
    "mov edi, [ebx + 20]",
    "2:",
    "test edi, edi",
    "jz 3f",
    "push dword ptr [esi]",
    "add esi, 4",
    "dec edi",
    "jmp 2b",
    "3:",
    "mov eax, [ebx + 4]",
    "mov edx, [ebx + 8]",
    "mov ecx, [ebx + 12]",
    "cld",
    "call dword ptr [ebx]",
    "mov [ebx + 24], eax",
    "mov [ebx + 28], edx",
    "cmp dword ptr [ebx + 32], 0",
    "je 4f",
    "fstp qword ptr [ebx + 40]",
    "4:",
    "lea esp, [ebp - 12]",
    "pop edi",
    "pop esi",
    "pop ebx",
    "pop ebp",
    "ret",
    // u32 agent_guard(f, arg): 0, or the code of the exception raised by f(arg)
    ".globl _agent_guard",
    "_agent_guard:",
    "push ebp",
    "mov ebp, esp",
    "push ebx",
    "push esi",
    "push edi",
    "lea eax, [_agent_handler]",
    "push eax",
    "push dword ptr fs:[0]",
    "mov dword ptr fs:[0], esp",
    "push dword ptr [ebp + 12]",
    "call dword ptr [ebp + 8]",
    "add esp, 4",
    "xor eax, eax",
    "_agent_guard_end:",
    "pop dword ptr fs:[0]",
    "add esp, 4",
    "pop edi",
    "pop esi",
    "pop ebx",
    "pop ebp",
    "ret",
    // EXCEPTION_DISPOSITION handler(record, frame, context, dispatcher)
    "_agent_handler:",
    "mov eax, [esp + 4]",
    "test dword ptr [eax + 4], 0x66",
    "jz 5f",
    "mov eax, 1",
    "ret",
    "5:",
    "cld",
    "mov esi, [esp + 8]",
    "mov edi, [eax]",
    // Parameter 1 of a Delphi exception is the exception object.
    "mov ecx, [eax + 24]",
    "mov dword ptr [_AGENT_FAULT_OBJECT], ecx",
    "push esi",
    "push edi",
    "push 0",
    "push eax",
    "lea eax, [_agent_resume]",
    "push eax",
    "push esi",
    "call {unwind}",
    "_agent_resume:",
    "pop edi",
    "pop esi",
    // The frame is [previous, handler, edi, esi, ebx, ebp].
    "mov esp, esi",
    "lea ebp, [esi + 20]",
    "mov eax, edi",
    "jmp _agent_guard_end",
    unwind = sym unwind_thunk,
);

/// Imports cannot be called by name from `global_asm`.
unsafe extern "system" fn unwind_thunk(frame: usize, target: usize, record: usize, value: usize) {
    unsafe { win::RtlUnwind(frame, target, record, value) }
}

/// Runs the call; on an exception returns its code and the Delphi exception object, if any.
pub unsafe fn invoke(c: &mut Call) -> Result<(), (u32, usize)> {
    unsafe { guarded(agent_delphi_call, c) }
}

unsafe fn guarded(f: unsafe extern "C" fn(*mut Call), arg: *mut Call) -> Result<(), (u32, usize)> {
    match unsafe { agent_guard(f, arg) } {
        0 => Ok(()),
        code => Err((code, if code == DELPHI_EXCEPTION { unsafe { AGENT_FAULT_OBJECT } } else { 0 })),
    }
}

/// Runs agent code that touches the program's memory: a bad pointer becomes an error.
pub fn protect(f: &mut dyn FnMut()) -> Result<(), (u32, usize)> {
    unsafe extern "C" fn run(arg: *mut Call) {
        unsafe { (*(arg as *mut &mut dyn FnMut()))() }
    }
    let mut f = f;
    unsafe { guarded(run, &mut f as *mut &mut dyn FnMut() as *mut Call) }
}
