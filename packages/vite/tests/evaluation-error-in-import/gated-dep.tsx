// fails once `slow-dep` is in flight, the gate is settled by the test
export const color: string = await (globalThis as any).__styleThisTestGate("color");
