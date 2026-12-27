import subprocess
import sys
import os

if __name__ == "__main__":
    # Run the FastAPI app with Gunicorn
    workers = os.environ.get("WORKERS") or os.process_cpu_count() or os.cpu_count() or 1

    # $PORT lets the benchmark tool pick the port; 8080 by default.
    port = os.environ.get("PORT", "8080")

    cmd = [
        "gunicorn",
        "--worker-class", "uvicorn.workers.UvicornWorker",
        "--workers", f"{workers}",
        "--bind", f"0.0.0.0:{port}",
        "--timeout", "120",
        "app:app"
    ]

    try:
        subprocess.run(cmd, check=True)
    except subprocess.CalledProcessError as e:
        print(f"Error starting Gunicorn server: {e}")
        sys.exit(1)
    except KeyboardInterrupt:
        print("\nShutting down server...")
        sys.exit(0)
