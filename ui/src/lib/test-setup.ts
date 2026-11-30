// jsdom has no ResizeObserver; bits-ui observes an opened Select's list once it is placed.
globalThis.ResizeObserver ??= class { observe() {} unobserve() {} disconnect() {} } as never;
