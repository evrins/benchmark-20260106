// $PORT lets the benchmark tool pick the port; 8080 by default.
const port = Number(process.env.PORT ?? 8080);
const workers = Math.max(1, Number.parseInt(process.env.WORKERS ?? "4", 10) || 1);

if (process.env.BUN_WORKER === "1") {
  const server = Bun.serve({
    // `routes` requires Bun v1.2.3+
    routes: {
      "/": Response.json({ msg: "OK", code: 0, data: {} }),
    },
    port,
    // SO_REUSEPORT lets all workers share the same port on Linux.
    reusePort: true,
  });

  console.log(`Worker ${process.pid} running at ${server.url}`);
} else {
  const children = Array.from({ length: workers }, () =>
    Bun.spawn({
      cmd: [process.execPath, import.meta.path],
      env: { ...process.env, BUN_WORKER: "1" },
      stdin: "inherit",
      stdout: "inherit",
      stderr: "inherit",
    })
  );

  let stopping = false;
  let failureCode: number | undefined;

  const stop = (signal: NodeJS.Signals) => {
    if (stopping) return;
    stopping = true;
    for (const child of children) child.kill(signal);
  };
  process.on("SIGINT", () => stop("SIGINT"));
  process.on("SIGTERM", () => stop("SIGTERM"));

  await Promise.all(
    children.map(async (child) => {
      const code = await child.exited;
      if (!stopping) {
        // A worker exited on its own; tear down the rest and fail the container.
        failureCode = typeof code === "number" && code !== 0 ? code : 1;
        stop("SIGTERM");
      }
    })
  );

  if (failureCode !== undefined) process.exit(failureCode);
}


