package main

import (
	"net/http"
	"os"

	"github.com/gin-gonic/gin"
)

func main() {
	gin.SetMode(gin.ReleaseMode)
	gin.DisableConsoleColor()

	// Create a Gin router without logger middleware
	r := gin.New()
	r.Use(gin.Recovery())

	// Define a GET endpoint at root path "/"
	r.GET("/", func(c *gin.Context) {
		// Return a simple JSON response
		c.JSON(http.StatusOK, gin.H{
			"data": map[string]string{},
			"msg":  "Ok",
			"code": 0,
		})
	})

	// Listen on $PORT so the benchmark tool can pick the port; 8080 default.
	port := os.Getenv("PORT")
	if port == "" {
		port = "8080"
	}
	r.Run(":" + port)
}
