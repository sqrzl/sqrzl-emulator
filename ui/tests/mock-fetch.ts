export function mockFetch(handle: (request: Request) => Response) {
  globalThis.fetch = (input, init) => {
    const request = input instanceof Request ? input : new Request(input, init);
    return Promise.resolve().then(() => handle(request));
  };
}
