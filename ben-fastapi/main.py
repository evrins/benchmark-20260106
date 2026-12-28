import os

import uvicorn

if __name__ == "__main__":
    # $WORKERS and $PORT are set by the benchmark harness; os.process_cpu_count()
    # reflects the container's cpuset when $WORKERS is unset.
    workers = int(
        os.environ.get("WORKERS") or os.process_cpu_count() or os.cpu_count() or 1
    )
    port = int(os.environ.get("PORT", "8080"))

    uvicorn.run(
        "app:app",
        host="0.0.0.0",
        port=port,
        workers=workers,
        loop="uvloop",
        http="httptools",
        access_log=False,
    )
