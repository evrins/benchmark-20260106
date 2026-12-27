package main

import (
	"net/http"
	"os"

	"github.com/labstack/echo/v5"
)

func main() {
	e := echo.New()

	// Simple JSON endpoint
	e.GET("/", func(c *echo.Context) error {
		return c.JSON(http.StatusOK, map[string]any{
			"msg":  "OK",
			"code": 0,
			"data": map[string]string{},
		})
	})

	// Listen on $PORT so the benchmark tool can pick the port; 8080 default.
	port := os.Getenv("PORT")
	if port == "" {
		port = "8080"
	}

	// Start the server
	if err := e.Start(":" + port); err != nil {
		e.Logger.Error("failed to start server", "error", err)
	}
}
