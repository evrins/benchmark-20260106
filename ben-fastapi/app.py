from fastapi import FastAPI, Response

# Static payload, pre-encoded once so each request only sends bytes.
BODY = b'{"message":"Hello from ben-fastapi!","status":"success"}'

# No OpenTelemetry providers are configured here; turning the hooks off avoids
# probing them on every request.
app = FastAPI(telemetry={"tracing": False, "metrics": False, "logs": False})


@app.get("/")
async def root():
    return Response(content=BODY, media_type="application/json")
