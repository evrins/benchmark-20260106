package main

import (
	"log"
	"os"

	"github.com/gofiber/fiber/v3"
)

func main() {
	app := fiber.New()

	// Define the root endpoint that returns simple JSON
	app.Get("/", func(c fiber.Ctx) error {
		return c.JSON(fiber.Map{
			"msg":  "OK",
			"data": map[string]string{},
			"code": 0,
		})
	})

	// Listen on $PORT so the benchmark tool can pick the port; 8080 default.
	port := os.Getenv("PORT")
	if port == "" {
		port = "8080"
	}
	log.Fatal(app.Listen(":" + port))
}
