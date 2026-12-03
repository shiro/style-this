// still evaluating when its sibling fails, the gate is settled by the test
export const size: string = await (globalThis as any).__styleThisTestGate("size");
