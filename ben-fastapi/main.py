import subprocess
import sys
import os

if __name__ == "__main__":
    # Run the FastAPI app with Gunicorn
    cpu_count = os.cpu_count()

    # $PORT lets the benchmark tool pick the port; 8080 by default.
    port = os.environ.get("PORT", "8080")

    cmd = [
        "gunicorn",
        "--worker-class", "uvicorn.workers.UvicornWorker",
        "--workers", f"{cpu_count * 2 + 1}",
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
