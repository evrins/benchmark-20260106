const server = Bun.serve({
  // `routes` requires Bun v1.2.3+
  routes: {
    "/":  Response.json({msg: "OK", code: 0, data: {}}),
  },

  // $PORT lets the benchmark tool pick the port; 8080 by default.
  port: Number(process.env.PORT ?? 8080)
});

console.log(`Server running at ${server.url}`);


